//! PDF minimo per esportare la cronologia: testo a spaziatura fissa (Courier),
//! A4, con a capo automatico e numeri di pagina. Nessuna libreria esterna.

const W: f32 = 595.0;
const H: f32 = 842.0;
const MARGIN: f32 = 42.0;
const SIZE: f32 = 9.0;
const LEAD: f32 = 11.5;
/// Courier: ogni carattere è largo 0,6 volte la dimensione del carattere
const COLS: usize = ((W - 2.0 * MARGIN) / (SIZE * 0.6)) as usize;

/// Un carattere in Windows-1252 (la codifica standard dei font PDF di base); '?' se manca.
fn cp1252(c: char) -> u8 {
    if (c as u32) < 0x80 {
        return c as u8;
    }
    let mut buf = [0u8; 4];
    let (b, _, bad) = encoding_rs::WINDOWS_1252.encode(c.encode_utf8(&mut buf));
    if bad || b.len() != 1 { b'?' } else { b[0] }
}

fn wrap(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.replace('\t', "    ");
        let chars: Vec<char> = line.chars().filter(|c| !c.is_control()).collect();
        if chars.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut i = 0;
        while i < chars.len() {
            let mut end = (i + COLS).min(chars.len());
            // spezza sull'ultimo spazio, se c'è
            if end < chars.len() {
                if let Some(sp) = chars[i..end].iter().rposition(|c| *c == ' ') {
                    if sp > COLS / 3 {
                        end = i + sp + 1;
                    }
                }
            }
            out.push(chars[i..end].iter().collect::<String>().trim_end().to_string());
            i = end;
        }
    }
    out
}

fn pdf_string(s: &str) -> Vec<u8> {
    let mut v = vec![b'('];
    for c in s.chars() {
        let b = cp1252(c);
        if matches!(b, b'(' | b')' | b'\\') {
            v.push(b'\\');
        }
        v.push(b);
    }
    v.push(b')');
    v
}

/// Crea il PDF: `title` in testa a ogni pagina.
pub fn make(title: &str, text: &str) -> Vec<u8> {
    let lines = wrap(text);
    let per_page = ((H - 2.0 * MARGIN - 2.0 * LEAD) / LEAD) as usize;
    let pages: Vec<&[String]> = if lines.is_empty() { vec![&[][..]] } else { lines.chunks(per_page).collect() };
    let n = pages.len();
    // oggetti: 1 catalogo, 2 pagine, 3 font, poi (pagina, contenuto) per ciascuna
    let mut objs: Vec<Vec<u8>> = Vec::new();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).into_bytes());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_vec());
    for (i, page) in pages.iter().enumerate() {
        let mut c: Vec<u8> = Vec::new();
        c.extend_from_slice(b"BT\n");
        c.extend_from_slice(format!("/F1 {SIZE} Tf {LEAD} TL {MARGIN} {} Td\n", H - MARGIN).as_bytes());
        let head = format!("{title}  -  pagina {} di {n}", i + 1);
        c.extend(pdf_string(&head));
        c.extend_from_slice(b" Tj T* T*\n");
        for l in page.iter() {
            c.extend(pdf_string(l));
            c.extend_from_slice(b" Tj T*\n");
        }
        c.extend_from_slice(b"ET\n");
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>", 5 + 2 * i).into_bytes());
        let mut stream = format!("<< /Length {} >>\nstream\n", c.len()).into_bytes();
        stream.extend(c);
        stream.extend_from_slice(b"endstream");
        objs.push(stream);
    }
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn pdf_valido() {
        let t: String = (0..200).map(|i| format!("riga {i} è perché (prova) \\ 😊 {}\n", "x".repeat(i % 150))).collect();
        let pdf = super::make("Cronologia con Mario", &t);
        let s = String::from_utf8_lossy(&pdf);
        assert!(s.starts_with("%PDF-1.4"));
        assert!(s.trim_end().ends_with("%%EOF"));
        assert!(s.contains("/Count 6") || s.contains("/Count 5") || s.contains("/Count 7"), "pagine");
        // l'offset di xref punta davvero alla tabella
        let x: usize = s.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(pdf[x..].starts_with(b"xref"));
    }
}
