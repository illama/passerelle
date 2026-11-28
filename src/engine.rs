//! Moteur d'exécution : transforme l'appui sur une touche du Stream Deck en
//! séquence d'entrées dont le rythme correspond au mode d'activation du jeu.
//!
//! Idée directrice : c'est le jeu qui interprète la durée d'appui. Quand une
//! même touche porte plusieurs fonctions (appui court / appui long, double
//! appui…), le plugin produit exactement le rythme qui déclenche la fonction
//! choisie, quelle que soit la durée réelle de l'appui sur le Stream Deck.
//!
//! Un seul fil d'exécution, une file d'événements datés : pas de minuterie
//! par touche. Les touches du clavier sont comptées : relâcher un bouton du
//! Stream Deck ne relâche pas une touche encore tenue par un autre.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use crate::catalogue::Mode;
use crate::input::Sink;
use crate::keys::{Input, Key, MouseButton};

const WHEEL_REPEAT: Duration = Duration::from_millis(50);
/// Écart entre modificateurs et touche, pour les jeux qui lisent l'état par image.
const MOD_GAP: Duration = Duration::from_millis(15);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plan {
    /// La touche suit le bouton (enfoncée tant qu'il l'est).
    Mirror,
    /// Appui bref au moment de l'appui, quelle que soit sa durée.
    Stroke,
    /// Deux appuis brefs.
    DoubleStroke,
    /// Enfoncée au moins cette durée (déclenchement sur appui long).
    HoldAtLeast(Duration),
    /// Un cran de molette puis répétition tant que le bouton est tenu.
    WheelRepeat,
    /// Un seul cran de molette.
    WheelOnce,
}

fn default_delay(name: &str) -> f32 {
    if name.contains("quicker") || name.ends_with("no_retrigger") {
        0.15
    } else if name.contains("medium") {
        0.5
    } else if name.contains("long") {
        1.5
    } else {
        0.25
    }
}

/// Choisit la séquence à jouer selon le mode d'activation.
/// Les modes inconnus (ajoutés par une future version du jeu) sont déduits
/// de leurs propriétés plutôt que de leur nom.
pub fn plan_for(name: &str, mode: &Mode, input: &Input) -> Plan {
    let name = name.to_ascii_lowercase();
    let tap_like = name.starts_with("tap") || name.contains("double_tap");
    if input.is_wheel() {
        return if tap_like { Plan::WheelOnce } else { Plan::WheelRepeat };
    }
    if mode.multi_tap >= 2 || name.contains("double_tap") {
        return Plan::DoubleStroke;
    }
    let threshold = if mode.press_threshold > 0.0 {
        Some(mode.press_threshold)
    } else if name.starts_with("delayed_") {
        Some(default_delay(&name))
    } else {
        None
    };
    if let Some(t) = threshold {
        // Marge de 100 ms au-delà du seuil du jeu.
        return Plan::HoldAtLeast(Duration::from_secs_f32(t + 0.1));
    }
    if name.starts_with("tap") || (mode.on_release && !mode.on_press && !mode.on_hold) {
        return Plan::Stroke;
    }
    let simple_press = mode.on_press && !mode.on_hold && !mode.retriggerable;
    if simple_press && (!mode.on_release || mode.release_threshold > 0.0) {
        return Plan::Stroke;
    }
    Plan::Mirror
}

enum Cmd {
    Press { slot: String, input: Input, plan: Plan },
    Release { slot: String },
    Tap { input: Input, plan: Plan },
    TapN { input: Input, plan: Plan, n: u32 },
    StrokeMs(u64),
    ReleaseAll,
}

#[derive(Debug, Clone)]
enum Task {
    Down(Input),
    Up(Input),
    Tap(Input, Plan),
    WheelTick { slot: String, generation: u64 },
}

struct Slot {
    input: Input,
    plan: Plan,
    down_at: Instant,
    generation: u64,
}

pub struct Core<S: Sink> {
    sink: S,
    stroke: Duration,
    keys: HashMap<Key, u32>,
    buttons: HashMap<MouseButton, u32>,
    slots: HashMap<String, Slot>,
    queue: BinaryHeap<Reverse<(Instant, u64)>>,
    tasks: HashMap<u64, Task>,
    seq: u64,
    pause: fn(Duration),
    queue_end: HashMap<Input, Instant>,
}

impl<S: Sink> Core<S> {
    pub fn new(sink: S, stroke_ms: u64) -> Self {
        Self {
            sink,
            stroke: Duration::from_millis(stroke_ms),
            keys: HashMap::new(),
            buttons: HashMap::new(),
            slots: HashMap::new(),
            queue: BinaryHeap::new(),
            tasks: HashMap::new(),
            seq: 0,
            pause: thread::sleep,
            queue_end: HashMap::new(),
        }
    }

    fn schedule(&mut self, at: Instant, task: Task) {
        self.seq += 1;
        self.queue.push(Reverse((at, self.seq)));
        self.tasks.insert(self.seq, task);
    }

    pub fn next_due(&self) -> Option<Instant> {
        self.queue.peek().map(|Reverse((t, _))| *t)
    }

    pub fn run_due(&mut self, now: Instant) {
        while let Some(&Reverse((at, id))) = self.queue.peek() {
            if at > now {
                break;
            }
            self.queue.pop();
            let Some(task) = self.tasks.remove(&id) else { continue };
            match task {
                Task::Down(i) => self.down(&i),
                Task::Up(i) => self.up(&i),
                Task::Tap(i, p) => self.tap(at, i, p),
                Task::WheelTick { slot, generation } => {
                    let delta = match self.slots.get(&slot) {
                        Some(s) if s.generation == generation => match s.input {
                            Input::Wheel { delta, .. } => delta,
                            _ => continue,
                        },
                        _ => continue,
                    };
                    self.sink.wheel(delta);
                    self.schedule(at + WHEEL_REPEAT, Task::WheelTick { slot, generation });
                }
            }
        }
    }

    fn key_down(&mut self, k: Key) {
        let n = self.keys.entry(k).or_insert(0);
        *n += 1;
        if *n == 1 {
            self.sink.key(k, true);
        }
    }

    fn key_up(&mut self, k: Key) {
        if let Some(n) = self.keys.get_mut(&k) {
            *n -= 1;
            if *n == 0 {
                self.keys.remove(&k);
                self.sink.key(k, false);
            }
        }
    }

    fn mods_down(&mut self, mods: &[Key]) {
        for &m in mods {
            self.key_down(m);
        }
        if !mods.is_empty() {
            (self.pause)(MOD_GAP);
        }
    }

    fn mods_up(&mut self, mods: &[Key]) {
        if !mods.is_empty() {
            (self.pause)(MOD_GAP);
        }
        for &m in mods.iter().rev() {
            self.key_up(m);
        }
    }

    /// Enfonce l'entrée (modificateurs puis touches).
    fn down(&mut self, input: &Input) {
        match input {
            Input::Keys { mods, keys } => {
                self.mods_down(mods);
                for &k in keys {
                    self.key_down(k);
                }
            }
            Input::Mouse { mods, buttons } => {
                self.mods_down(mods);
                for &b in buttons {
                    let n = self.buttons.entry(b).or_insert(0);
                    *n += 1;
                    if *n == 1 {
                        self.sink.button(b, true);
                    }
                }
            }
            Input::Wheel { mods, .. } => self.mods_down(mods),
        }
    }

    fn up(&mut self, input: &Input) {
        match input {
            Input::Keys { mods, keys } => {
                for &k in keys.iter().rev() {
                    self.key_up(k);
                }
                self.mods_up(mods);
            }
            Input::Mouse { mods, buttons } => {
                for &b in buttons.iter().rev() {
                    if let Some(n) = self.buttons.get_mut(&b) {
                        *n -= 1;
                        if *n == 0 {
                            self.buttons.remove(&b);
                            self.sink.button(b, false);
                        }
                    }
                }
                self.mods_up(mods);
            }
            Input::Wheel { mods, .. } => self.mods_up(mods),
        }
    }

    fn stroke_at(&mut self, now: Instant, input: &Input, hold: Duration) {
        self.down(input);
        self.schedule(now + hold, Task::Up(input.clone()));
    }

    fn wheel_once(&mut self, input: &Input) {
        if let Input::Wheel { delta, .. } = input {
            self.down(input);
            self.sink.wheel(*delta);
            self.up(input);
        }
    }

    pub fn press(&mut self, now: Instant, slot: &str, input: Input, plan: Plan) {
        if self.slots.contains_key(slot) {
            return; // répétition automatique ou double événement
        }
        self.seq += 1;
        let generation = self.seq;
        match plan {
            Plan::Mirror | Plan::HoldAtLeast(_) => self.down(&input),
            Plan::Stroke => self.stroke_at(now, &input, self.stroke),
            Plan::DoubleStroke => {
                let s = self.stroke;
                self.stroke_at(now, &input, s);
                self.schedule(now + s * 2, Task::Down(input.clone()));
                self.schedule(now + s * 3, Task::Up(input.clone()));
            }
            Plan::WheelOnce => self.wheel_once(&input),
            Plan::WheelRepeat => {
                if let Input::Wheel { delta, .. } = input {
                    self.down(&input);
                    self.sink.wheel(delta);
                    self.schedule(now + WHEEL_REPEAT * 4, Task::WheelTick { slot: slot.to_string(), generation });
                }
            }
        }
        self.slots.insert(slot.to_string(), Slot { input, plan, down_at: now, generation });
    }

    pub fn release(&mut self, now: Instant, slot: &str) {
        let Some(s) = self.slots.remove(slot) else { return };
        let min = match s.plan {
            Plan::Mirror => self.stroke,
            Plan::HoldAtLeast(d) => d.max(self.stroke),
            Plan::WheelRepeat => {
                self.up(&s.input);
                return;
            }
            _ => return,
        };
        let at = s.down_at + min;
        if at <= now {
            self.up(&s.input);
        } else {
            self.schedule(at, Task::Up(s.input));
        }
    }

    /// Appui complet (bouton bascule) : rythme du mode, durée minimale.
    pub fn tap(&mut self, now: Instant, input: Input, plan: Plan) {
        match plan {
            Plan::Mirror | Plan::Stroke => self.stroke_at(now, &input, self.stroke),
            Plan::HoldAtLeast(d) => self.stroke_at(now, &input, d.max(self.stroke)),
            Plan::DoubleStroke => {
                self.press(now, "\u{0}tap", input, plan);
                self.slots.remove("\u{0}tap");
            }
            Plan::WheelOnce | Plan::WheelRepeat => self.wheel_once(&input),
        }
    }

    /// Plusieurs appuis espacés (crans d'une molette du Stream Deck).
    pub fn tap_n(&mut self, now: Instant, input: Input, plan: Plan, n: u32) {
        let gap = match plan {
            Plan::HoldAtLeast(d) => d.max(self.stroke) + self.stroke,
            Plan::DoubleStroke => self.stroke * 5,
            Plan::WheelOnce | Plan::WheelRepeat => self.stroke / 2,
            _ => self.stroke * 2,
        };
        // Les appuis s'enchaînent après ceux déjà prévus pour la même entrée.
        let busy = self.queue_end.get(&input).copied().filter(|t| *t > now).unwrap_or(now);
        for i in 0..n.min(20) {
            self.schedule(busy + gap * i, Task::Tap(input.clone(), plan));
        }
        self.queue_end.insert(input, busy + gap * n.min(20));
    }

    /// Relâche tout (arrêt du plugin, perte de connexion).
    pub fn release_all(&mut self) {
        self.slots.clear();
        self.queue.clear();
        self.tasks.clear();
        self.queue_end.clear();
        for k in self.keys.drain().map(|(k, _)| k).collect::<Vec<_>>() {
            self.sink.key(k, false);
        }
        for b in self.buttons.drain().map(|(b, _)| b).collect::<Vec<_>>() {
            self.sink.button(b, false);
        }
    }
}

/// Poignée vers le fil d'exécution.
#[derive(Clone)]
pub struct Engine {
    tx: Sender<Cmd>,
}

impl Engine {
    pub fn start<S: Sink + 'static>(sink: S, stroke_ms: u64) -> Self {
        let (tx, rx) = channel();
        thread::Builder::new()
            .name("passerelle-entrees".into())
            .spawn(move || run(Core::new(sink, stroke_ms), rx))
            .expect("fil d'exécution des entrées");
        Self { tx }
    }

    pub fn press(&self, slot: &str, input: Input, plan: Plan) {
        let _ = self.tx.send(Cmd::Press { slot: slot.to_string(), input, plan });
    }
    pub fn release(&self, slot: &str) {
        let _ = self.tx.send(Cmd::Release { slot: slot.to_string() });
    }
    pub fn tap(&self, input: Input, plan: Plan) {
        let _ = self.tx.send(Cmd::Tap { input, plan });
    }
    pub fn tap_n(&self, input: Input, plan: Plan, n: u32) {
        let _ = self.tx.send(Cmd::TapN { input, plan, n });
    }
    pub fn set_stroke_ms(&self, ms: u64) {
        let _ = self.tx.send(Cmd::StrokeMs(ms));
    }
    pub fn release_all(&self) {
        let _ = self.tx.send(Cmd::ReleaseAll);
    }
}

fn run<S: Sink>(mut core: Core<S>, rx: Receiver<Cmd>) {
    loop {
        let cmd = match core.next_due() {
            Some(due) => match rx.recv_timeout(due.saturating_duration_since(Instant::now())) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            },
            None => match rx.recv() {
                Ok(c) => Some(c),
                Err(_) => break,
            },
        };
        let now = Instant::now();
        match cmd {
            Some(Cmd::Press { slot, input, plan }) => core.press(now, &slot, input, plan),
            Some(Cmd::Release { slot }) => core.release(now, &slot),
            Some(Cmd::Tap { input, plan }) => core.tap(now, input, plan),
            Some(Cmd::TapN { input, plan, n }) => core.tap_n(now, input, plan, n),
            Some(Cmd::StrokeMs(ms)) => core.stroke = Duration::from_millis(ms.clamp(20, 500)),
            Some(Cmd::ReleaseAll) => core.release_all(),
            None => {}
        }
        core.run_due(Instant::now());
    }
    core.release_all();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::parse;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Rec(Arc<Mutex<Vec<String>>>);
    impl Sink for Rec {
        fn key(&mut self, k: Key, down: bool) {
            self.0.lock().unwrap().push(format!("{}{:02X}", if down { '+' } else { '-' }, k.dik));
        }
        fn button(&mut self, b: MouseButton, down: bool) {
            self.0.lock().unwrap().push(format!("{}{b:?}", if down { '+' } else { '-' }));
        }
        fn wheel(&mut self, d: i32) {
            self.0.lock().unwrap().push(format!("w{d}"));
        }
    }
    impl Rec {
        fn take(&self) -> Vec<String> {
            std::mem::take(&mut self.0.lock().unwrap())
        }
    }

    fn core() -> (Core<Rec>, Rec) {
        let rec = Rec::default();
        let mut c = Core::new(rec.clone(), 60);
        c.pause = |_| {};
        (c, rec)
    }
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }
    fn mode(p: bool, h: bool, r: bool, t: bool) -> Mode {
        Mode { on_press: p, on_hold: h, on_release: r, retriggerable: t, multi_tap: 1, ..Default::default() }
    }

    #[test]
    fn choix_des_sequences() {
        let n = parse("n").unwrap();
        let w = parse("mwheel_up").unwrap();
        let tap = Mode { release_threshold: 0.25, ..mode(false, false, true, false) };
        assert_eq!(plan_for("tap", &tap, &n), Plan::Stroke);
        assert_eq!(plan_for("press", &mode(true, false, false, false), &n), Plan::Stroke);
        assert_eq!(plan_for("hold", &mode(true, false, true, true), &n), Plan::Mirror);
        assert_eq!(plan_for("smart_toggle", &Mode { release_delay: 0.25, ..mode(true, false, true, false) }, &n), Plan::Mirror);
        assert_eq!(plan_for("double_tap", &Mode { multi_tap: 2, ..mode(true, false, false, false) }, &n), Plan::DoubleStroke);
        let long = Mode { press_threshold: 1.5, ..mode(true, false, false, false) };
        assert_eq!(plan_for("delayed_press_long", &long, &n), Plan::HoldAtLeast(Duration::from_secs_f32(1.6)));
        assert_eq!(plan_for("delayed_hold", &Mode::default(), &n), Plan::HoldAtLeast(Duration::from_secs_f32(0.35)));
        assert_eq!(plan_for("press", &mode(true, true, false, false), &w), Plan::WheelRepeat);
        // Mode inconnu : déduit de ses propriétés.
        assert_eq!(plan_for("nouveau_mode", &mode(true, false, true, true), &n), Plan::Mirror);
    }

    #[test]
    fn appui_bref_independant_de_la_duree() {
        let (mut c, rec) = core();
        let t = Instant::now();
        c.press(t, "a", parse("lalt+n").unwrap(), Plan::Stroke);
        assert_eq!(rec.take(), ["+38", "+31"]);
        c.release(t + ms(2000), "a");
        c.run_due(t + ms(59));
        assert!(rec.take().is_empty());
        c.run_due(t + ms(60));
        assert_eq!(rec.take(), ["-31", "-38"]);
    }

    #[test]
    fn appui_long_garanti() {
        let (mut c, rec) = core();
        let t = Instant::now();
        c.press(t, "a", parse("f").unwrap(), Plan::HoldAtLeast(ms(1600)));
        c.release(t + ms(100), "a"); // relâché trop tôt sur le Stream Deck
        c.run_due(t + ms(1599));
        assert_eq!(rec.take(), ["+21"]);
        c.run_due(t + ms(1600));
        assert_eq!(rec.take(), ["-21"]);
    }

    #[test]
    fn double_appui() {
        let (mut c, rec) = core();
        let t = Instant::now();
        c.press(t, "a", parse("g").unwrap(), Plan::DoubleStroke);
        c.release(t, "a");
        c.run_due(t + ms(500));
        assert_eq!(rec.take(), ["+22", "-22", "+22", "-22"]);
    }

    #[test]
    fn touches_partagees_comptees() {
        let (mut c, rec) = core();
        let t = Instant::now();
        c.press(t, "a", parse("lshift+w").unwrap(), Plan::Mirror);
        c.press(t, "b", parse("lshift").unwrap(), Plan::Mirror);
        c.release(t + ms(500), "a");
        // Maj reste enfoncée : le bouton b la tient encore.
        assert_eq!(rec.take(), ["+2A", "+11", "-11"]);
        c.release(t + ms(600), "b");
        assert_eq!(rec.take(), ["-2A"]);
    }

    #[test]
    fn molette_repetee_tant_que_tenue() {
        let (mut c, rec) = core();
        let t = Instant::now();
        c.press(t, "z", parse("mwheel_up").unwrap(), Plan::WheelRepeat);
        c.run_due(t + ms(300));
        c.release(t + ms(300), "z");
        c.run_due(t + ms(1000));
        // t, puis t+200, t+250, t+300 ms
        assert_eq!(rec.take(), ["w1", "w1", "w1", "w1"]);
    }

    #[test]
    fn crans_de_molette_espaces() {
        let (mut c, rec) = core();
        let t = Instant::now();
        c.tap_n(t, parse("np_add").unwrap(), Plan::Stroke, 3);
        c.run_due(t + ms(1000));
        assert_eq!(rec.take(), ["+4E", "-4E", "+4E", "-4E", "+4E", "-4E"]);
    }

    #[test]
    fn tout_relacher() {
        let (mut c, rec) = core();
        let t = Instant::now();
        c.press(t, "a", parse("lctrl+mouse1").unwrap(), Plan::Mirror);
        rec.take();
        c.release_all();
        let mut ev = rec.take();
        ev.sort();
        assert_eq!(ev, ["-1D", "-Left"]);
    }
}
