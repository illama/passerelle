//! Lecture de `Data.p4k` (archive ZIP64 de Star Citizen).
//!
//! Particularités par rapport à un ZIP classique :
//! - les en-têtes locaux peuvent porter la signature `PK\x03\x14` ;
//! - les entrées sont stockées (0) ou compressées en ZStandard (méthode 100) ;
//! - certaines entrées sont chiffrées en AES-128-CBC (IV nul) : l'octet 168 du
//!   champ « extra » du répertoire central est alors non nul.
//!
//! Depuis 2026, CIG livre aussi un format « p4k v2 » (surnommé JiJi) sans
//! répertoire central ZIP : un pied de 175 octets terminé par `02 00 J i j i`,
//! une table d'entrées de 204 octets et une table de noms séparée. Les deux
//! formats sont reconnus automatiquement.
//!
//! Le répertoire central de Data.p4k contient plus d'un million d'entrées.
//! Il est parcouru une seule fois, en flux, sans allouer de chaîne par entrée :
//! on ne garde que les fichiers recherchés.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use aes::Aes128;
use aes::cipher::{Array, BlockCipherDecrypt, KeyInit};

/// Clé AES des archives P4K.
const P4K_KEY: [u8; 16] = [
    0x5E, 0x7A, 0x20, 0x02, 0x30, 0x2E, 0xEB, 0x1A, 0x3B, 0xB6, 0x17, 0xC3, 0x0F, 0xDE, 0x1E, 0x47,
];

const SIG_EOCD: u32 = 0x0605_4b50;
const SIG_ZIP64_LOCATOR: u32 = 0x0706_4b50;
const SIG_ZIP64_EOCD: u32 = 0x0606_4b50;
const SIG_CENTRAL: u32 = 0x0201_4b50;
const SIG_LOCAL: u32 = 0x0403_4b50;
const SIG_LOCAL_P4K: u32 = 0x1403_4b50;

const METHOD_STORED: u16 = 0;
const METHOD_ZSTD: u16 = 100;

/// Taille maximale acceptée pour un fichier extrait (garde-fou).
const MAX_ENTRY_SIZE: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub method: u16,
    pub compressed_size: u64,
    pub size: u64,
    pub header_offset: u64,
    pub encrypted: bool,
    /// Faux pour le format v2 : `header_offset` pointe directement sur les données.
    pub local_header: bool,
}

pub struct P4k {
    file: File,
    format: Format,
    entries_total: u64,
}

enum Format {
    /// ZIP64 classique : répertoire central.
    Zip { cd_offset: u64, cd_size: u64 },
    /// p4k v2 : table d'entrées + table de noms, données sans en-tête local.
    V2 { dir_offset: u64, names_offset: u64, names_size: u64 },
}

const V2_FOOTER: usize = 175;
const V2_ENTRY: usize = 204;
const V2_MAGIC: [u8; 6] = [2, 0, b'J', b'i', b'j', b'i'];

fn err(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn u64_at(b: &[u8], o: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(a)
}

/// Compare un nom d'entrée au chemin voulu, sans tenir compte de la casse
/// ni du type de séparateur (`\` ou `/`).
fn same_path(entry: &[u8], wanted: &[u8]) -> bool {
    entry.len() == wanted.len()
        && entry.iter().zip(wanted).all(|(&a, &b)| {
            let a = if a == b'\\' { b'/' } else { a.to_ascii_lowercase() };
            let b = if b == b'\\' { b'/' } else { b.to_ascii_lowercase() };
            a == b
        })
}

impl P4k {
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        if len < 22 {
            return Err(err("fichier trop petit pour être une archive"));
        }

        // Fin du répertoire central : dans les 64 Kio + 22 derniers octets.
        let tail_len = len.min(65_557);
        file.seek(SeekFrom::Start(len - tail_len))?;
        let mut tail = vec![0u8; tail_len as usize];
        file.read_exact(&mut tail)?;

        if tail.len() >= V2_FOOTER && tail.ends_with(&V2_MAGIC) {
            return Self::open_v2(file, &tail[tail.len() - V2_FOOTER..], len);
        }

        let eocd = (0..=tail.len() - 22)
            .rev()
            .find(|&i| u32_at(&tail, i) == SIG_EOCD)
            .ok_or_else(|| err("fin de répertoire central introuvable"))?;

        let mut entries_total = u16_at(&tail, eocd + 10) as u64;
        let mut cd_size = u32_at(&tail, eocd + 12) as u64;
        let mut cd_offset = u32_at(&tail, eocd + 16) as u64;

        // Localisateur ZIP64 juste avant la fin du répertoire central.
        if eocd >= 20 && u32_at(&tail, eocd - 20) == SIG_ZIP64_LOCATOR {
            let z64_offset = u64_at(&tail, eocd - 20 + 8);
            file.seek(SeekFrom::Start(z64_offset))?;
            let mut rec = [0u8; 56];
            file.read_exact(&mut rec)?;
            if u32_at(&rec, 0) != SIG_ZIP64_EOCD {
                return Err(err("enregistrement ZIP64 invalide"));
            }
            entries_total = u64_at(&rec, 32);
            cd_size = u64_at(&rec, 40);
            cd_offset = u64_at(&rec, 48);
        }

        if cd_offset.checked_add(cd_size).is_none_or(|end| end > len) {
            return Err(err("répertoire central hors de l'archive"));
        }
        Ok(Self { file, format: Format::Zip { cd_offset, cd_size }, entries_total })
    }

    fn open_v2(file: File, footer: &[u8], len: u64) -> io::Result<Self> {
        let count = u64_at(footer, 0);
        let dir_offset = u64_at(footer, 16);
        let dir_size = u64_at(footer, 24);
        let names_offset = u64_at(footer, 40);
        let names_size = u64_at(footer, 48);
        let end = len - V2_FOOTER as u64;
        let inside = |o: u64, s: u64| o.checked_add(s).is_some_and(|e| e <= end);
        if count.checked_mul(V2_ENTRY as u64) != Some(dir_size)
            || !inside(dir_offset, dir_size)
            || !inside(names_offset, names_size)
        {
            return Err(err("pied p4k v2 incohérent"));
        }
        Ok(Self { file, format: Format::V2 { dir_offset, names_offset, names_size }, entries_total: count })
    }

    #[cfg(test)]
    pub fn entry_count(&self) -> u64 {
        self.entries_total
    }

    /// Cherche plusieurs fichiers en un seul passage du répertoire central.
    /// Le résultat est dans le même ordre que `wanted`.
    pub fn find(&mut self, wanted: &[&str]) -> io::Result<Vec<Option<Entry>>> {
        match self.format {
            Format::Zip { cd_offset, cd_size } => self.find_zip(wanted, cd_offset, cd_size),
            Format::V2 { dir_offset, names_offset, names_size } => {
                self.find_v2(wanted, dir_offset, names_offset, names_size)
            }
        }
    }

    fn find_zip(&mut self, wanted: &[&str], cd_offset: u64, cd_size: u64) -> io::Result<Vec<Option<Entry>>> {
        let mut found: Vec<Option<Entry>> = vec![None; wanted.len()];
        let mut remaining = wanted.len();
        let lens: Vec<usize> = wanted.iter().map(|w| w.len()).collect();

        self.file.seek(SeekFrom::Start(cd_offset))?;
        let mut reader = BufReader::with_capacity(1 << 20, (&self.file).take(cd_size));
        let mut fixed = [0u8; 46];
        let mut var = Vec::with_capacity(1024);

        while remaining > 0 {
            match reader.read_exact(&mut fixed) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(e),
            }
            if u32_at(&fixed, 0) != SIG_CENTRAL {
                return Err(err("entrée du répertoire central corrompue"));
            }
            let name_len = u16_at(&fixed, 28) as usize;
            let extra_len = u16_at(&fixed, 30) as usize;
            let comment_len = u16_at(&fixed, 32) as usize;
            let var_len = name_len + extra_len + comment_len;

            // Filtre rapide sur la longueur : la plupart des entrées sont sautées
            // sans même lire leur nom.
            let candidate = lens.iter().enumerate().any(|(i, &l)| l == name_len && found[i].is_none());
            if !candidate {
                io::copy(&mut (&mut reader).take(var_len as u64), &mut io::sink())?;
                continue;
            }

            var.resize(var_len, 0);
            reader.read_exact(&mut var)?;
            let name = &var[..name_len];
            let Some(idx) = wanted
                .iter()
                .enumerate()
                .position(|(i, w)| found[i].is_none() && same_path(name, w.as_bytes()))
            else {
                continue;
            };

            let extra = &var[name_len..name_len + extra_len];
            let mut compressed_size = u32_at(&fixed, 20) as u64;
            let mut size = u32_at(&fixed, 24) as u64;
            let mut header_offset = u32_at(&fixed, 42) as u64;
            apply_zip64_extra(extra, &mut size, &mut compressed_size, &mut header_offset);

            found[idx] = Some(Entry {
                name: String::from_utf8_lossy(name).into_owned(),
                method: u16_at(&fixed, 10),
                compressed_size,
                size,
                header_offset,
                encrypted: extra.len() > 168 && extra[168] != 0,
                local_header: true,
            });
            remaining -= 1;
        }
        Ok(found)
    }

    /// v2 : on repère d'abord la position des noms voulus dans la table des
    /// noms (lue en flux), puis on parcourt la table d'entrées à la recherche
    /// de ces positions. Rien n'est chargé en entier.
    fn find_v2(
        &mut self,
        wanted: &[&str],
        dir_offset: u64,
        names_offset: u64,
        names_size: u64,
    ) -> io::Result<Vec<Option<Entry>>> {
        let mut name_pos: Vec<Option<u64>> = vec![None; wanted.len()];
        self.file.seek(SeekFrom::Start(names_offset))?;
        let mut reader = BufReader::with_capacity(1 << 20, (&self.file).take(names_size));
        let mut buf = Vec::with_capacity(256);
        let mut pos = 0u64;
        let mut remaining = wanted.len();
        while remaining > 0 {
            buf.clear();
            let n = io::BufRead::read_until(&mut reader, 0, &mut buf)?;
            if n == 0 {
                break;
            }
            let name = buf.strip_suffix(&[0]).unwrap_or(&buf);
            if let Some(i) = wanted
                .iter()
                .enumerate()
                .position(|(i, w)| name_pos[i].is_none() && same_path(name, w.as_bytes()))
            {
                name_pos[i] = Some(pos);
                remaining -= 1;
            }
            pos += n as u64;
        }

        let mut found: Vec<Option<Entry>> = vec![None; wanted.len()];
        let mut remaining = name_pos.iter().filter(|p| p.is_some()).count();
        self.file.seek(SeekFrom::Start(dir_offset))?;
        let mut reader = BufReader::with_capacity(1 << 20, (&self.file).take(self.entries_total * V2_ENTRY as u64));
        let mut rec = [0u8; V2_ENTRY];
        while remaining > 0 {
            match reader.read_exact(&mut rec) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(e),
            }
            let name_offset = u64_at(&rec, 42);
            let Some(i) = name_pos.iter().position(|p| *p == Some(name_offset)) else { continue };
            if found[i].is_some() {
                continue;
            }
            found[i] = Some(Entry {
                name: wanted[i].to_string(),
                method: u16_at(&rec, 0),
                compressed_size: u64_at(&rec, 10),
                size: u64_at(&rec, 18),
                header_offset: u64_at(&rec, 26),
                encrypted: u16_at(&rec, 178) == 1,
                local_header: false,
            });
            remaining -= 1;
        }
        Ok(found)
    }

    /// Extrait et décompresse une entrée.
    pub fn read(&mut self, entry: &Entry) -> io::Result<Vec<u8>> {
        if entry.size > MAX_ENTRY_SIZE || entry.compressed_size > MAX_ENTRY_SIZE {
            return Err(err(format!("{} : taille anormale", entry.name)));
        }
        self.file.seek(SeekFrom::Start(entry.header_offset))?;
        if entry.local_header {
            let mut local = [0u8; 30];
            self.file.read_exact(&mut local)?;
            let sig = u32_at(&local, 0);
            if sig != SIG_LOCAL && sig != SIG_LOCAL_P4K {
                return Err(err(format!("{} : en-tête local invalide", entry.name)));
            }
            let skip = u16_at(&local, 26) as i64 + u16_at(&local, 28) as i64;
            self.file.seek(SeekFrom::Current(skip))?;
        }

        let mut data = vec![0u8; entry.compressed_size as usize];
        self.file.read_exact(&mut data)?;

        if entry.encrypted {
            decrypt_in_place(&mut data);
        }

        match entry.method {
            METHOD_STORED => {
                data.truncate(entry.size as usize);
                Ok(data)
            }
            METHOD_ZSTD => {
                // Une seule trame : le bourrage AES éventuel après la trame est ignoré.
                let mut src: &[u8] = &data;
                let mut dec = ruzstd::decoding::StreamingDecoder::new(&mut src)
                    .map_err(|e| err(format!("{} : zstd : {e}", entry.name)))?;
                let mut out = Vec::with_capacity(entry.size as usize);
                dec.read_to_end(&mut out)?;
                Ok(out)
            }
            m => Err(err(format!("{} : méthode de compression {m} non gérée", entry.name))),
        }
    }
}

fn apply_zip64_extra(extra: &[u8], size: &mut u64, csize: &mut u64, offset: &mut u64) {
    let mut o = 0;
    while o + 4 <= extra.len() {
        let tag = u16_at(extra, o);
        let len = u16_at(extra, o + 2) as usize;
        let body = &extra[o + 4..(o + 4 + len).min(extra.len())];
        if tag == 0x0001 {
            let mut p = 0;
            let mut next = |v: &mut u64| {
                if p + 8 <= body.len() {
                    *v = u64_at(body, p);
                    p += 8;
                }
            };
            if *size == 0xFFFF_FFFF {
                next(size);
            }
            if *csize == 0xFFFF_FFFF {
                next(csize);
            }
            if *offset == 0xFFFF_FFFF {
                next(offset);
            }
            return;
        }
        o += 4 + len;
    }
}

/// AES-128-CBC, IV nul, sans retrait de bourrage (le flux zstd s'arrête seul).
fn decrypt_in_place(data: &mut [u8]) {
    let cipher = Aes128::new(&Array::from(P4K_KEY));
    let mut prev = [0u8; 16];
    for chunk in data.chunks_exact_mut(16) {
        let mut cur = [0u8; 16];
        cur.copy_from_slice(chunk);
        let mut block = Array::from(cur);
        cipher.decrypt_block(&mut block);
        for (i, b) in block.iter().enumerate() {
            chunk[i] = b ^ prev[i];
        }
        prev = cur;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    /// Construit une petite archive ZIP64 au format P4K (une entrée stockée).
    fn build_archive(name: &str, content: &[u8]) -> Vec<u8> {
        build_zip64(&[(name, content.to_vec(), false, false)])
    }

    /// Archive ZIP64 au format P4K : (nom, contenu, compressé zstd, chiffré AES).
    pub(crate) fn build_zip64(files: &[(&str, Vec<u8>, bool, bool)]) -> Vec<u8> {
        use aes::cipher::BlockCipherEncrypt;
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for (name, content, zstd, crypt) in files {
            let offset = out.len() as u64;
            let mut data = if *zstd {
                ruzstd::encoding::compress_to_vec(&content[..], ruzstd::encoding::CompressionLevel::Fastest)
            } else {
                content.clone()
            };
            if *crypt {
                data.resize(data.len().div_ceil(16) * 16, 0);
                let cipher = Aes128::new(&Array::from(P4K_KEY));
                let mut prev = [0u8; 16];
                for chunk in data.chunks_exact_mut(16) {
                    for (i, b) in chunk.iter_mut().enumerate() {
                        *b ^= prev[i];
                    }
                    let mut block = Array::from(<[u8; 16]>::try_from(&*chunk).unwrap());
                    cipher.encrypt_block(&mut block);
                    chunk.copy_from_slice(&block);
                    prev.copy_from_slice(chunk);
                }
            }
            out.extend_from_slice(&SIG_LOCAL_P4K.to_le_bytes());
            out.extend_from_slice(&[0u8; 22]);
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&data);

            let mut extra = Vec::new();
            extra.extend_from_slice(&1u16.to_le_bytes());
            extra.extend_from_slice(&24u16.to_le_bytes());
            extra.extend_from_slice(&(content.len() as u64).to_le_bytes());
            extra.extend_from_slice(&(data.len() as u64).to_le_bytes());
            extra.extend_from_slice(&offset.to_le_bytes());
            extra.resize(170, 0);
            extra[168] = *crypt as u8;
            cd.extend_from_slice(&SIG_CENTRAL.to_le_bytes());
            cd.extend_from_slice(&[0u8; 6]);
            cd.extend_from_slice(&(if *zstd { METHOD_ZSTD } else { METHOD_STORED }).to_le_bytes());
            cd.extend_from_slice(&[0u8; 8]);
            cd.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
            cd.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
            cd.extend_from_slice(&(name.len() as u16).to_le_bytes());
            cd.extend_from_slice(&(extra.len() as u16).to_le_bytes());
            cd.extend_from_slice(&[0u8; 10]);
            cd.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
            cd.extend_from_slice(name.as_bytes());
            cd.extend_from_slice(&extra);
        }
        let cd_offset = out.len() as u64;
        out.extend_from_slice(&cd);
        let n = files.len() as u64;

        let z64 = out.len() as u64;
        out.extend_from_slice(&SIG_ZIP64_EOCD.to_le_bytes());
        out.extend_from_slice(&44u64.to_le_bytes());
        out.extend_from_slice(&[0u8; 12]);
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&(cd.len() as u64).to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&SIG_ZIP64_LOCATOR.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&z64.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&SIG_EOCD.to_le_bytes());
        out.extend_from_slice(&[0u8; 4]);
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
        out.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        out.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn lit_une_entree_zip64() {
        let dir = std::env::temp_dir().join(format!("passerelle-p4k-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Data.p4k");
        let bytes = build_archive("Data\\Libs\\Config\\defaultProfile.xml", b"<profile/>");
        std::fs::File::create(&path).unwrap().write_all(&bytes).unwrap();

        let mut p4k = P4k::open(&path).unwrap();
        assert_eq!(p4k.entry_count(), 1);
        let found = p4k.find(&["Data/Libs/Config/defaultprofile.xml", "Data/absent.ini"]).unwrap();
        let entry = found[0].as_ref().expect("entrée trouvée");
        assert!(found[1].is_none());
        assert!(!entry.encrypted);
        assert_eq!(p4k.read(entry).unwrap(), b"<profile/>");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn lit_le_format_v2() {
        let name = "Data/Libs/Config/defaultProfile.xml";
        let content = b"<v2/>";
        let mut out = Vec::new();
        out.extend_from_slice(content); // données à l'offset 0
        let names_offset = out.len() as u64;
        out.extend_from_slice(b"Data/autre.txt\0");
        let name_off = out.len() as u64 - names_offset;
        out.extend_from_slice(name.as_bytes());
        out.push(0);
        let names_size = out.len() as u64 - names_offset;
        let dir_offset = out.len() as u64;
        for (noff, size) in [(0u64, 0u64), (name_off, content.len() as u64)] {
            let mut rec = [0u8; V2_ENTRY];
            rec[10..18].copy_from_slice(&size.to_le_bytes());
            rec[18..26].copy_from_slice(&size.to_le_bytes());
            rec[42..50].copy_from_slice(&noff.to_le_bytes());
            out.extend_from_slice(&rec);
        }
        let mut footer = [0u8; V2_FOOTER];
        footer[0..8].copy_from_slice(&2u64.to_le_bytes());
        footer[16..24].copy_from_slice(&dir_offset.to_le_bytes());
        footer[24..32].copy_from_slice(&(2 * V2_ENTRY as u64).to_le_bytes());
        footer[40..48].copy_from_slice(&names_offset.to_le_bytes());
        footer[48..56].copy_from_slice(&names_size.to_le_bytes());
        footer[V2_FOOTER - 6..].copy_from_slice(&V2_MAGIC);
        out.extend_from_slice(&footer);

        let dir = std::env::temp_dir().join(format!("passerelle-p4k2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Data.p4k");
        std::fs::write(&path, &out).unwrap();
        let mut p4k = P4k::open(&path).unwrap();
        let found = p4k.find(&["data\\libs\\config\\defaultprofile.xml"]).unwrap();
        let e = found[0].as_ref().expect("trouvée");
        assert_eq!(p4k.read(e).unwrap(), content);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn dechiffrement_cbc_inverse_du_chiffrement() {
        use aes::cipher::BlockCipherEncrypt;
        let plain = *b"0123456789abcdefFEDCBA9876543210";
        let cipher = Aes128::new(&Array::from(P4K_KEY));
        let mut enc = plain;
        let mut prev = [0u8; 16];
        for chunk in enc.chunks_exact_mut(16) {
            for (i, b) in chunk.iter_mut().enumerate() {
                *b ^= prev[i];
            }
            let mut block = Array::from(<[u8; 16]>::try_from(&*chunk).unwrap());
            cipher.encrypt_block(&mut block);
            chunk.copy_from_slice(&block);
            prev.copy_from_slice(chunk);
        }
        decrypt_in_place(&mut enc);
        assert_eq!(enc, plain);
    }
}
