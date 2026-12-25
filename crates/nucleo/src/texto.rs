//! Texto en español: sin tildes, en minúsculas y en palabras.

pub fn normalizar(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => o.push('a'),
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => o.push('e'),
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => o.push('i'),
            'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => o.push('o'),
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => o.push('u'),
            'ñ' | 'Ñ' => o.push('n'),
            'ç' | 'Ç' => o.push('c'),
            _ => o.extend(c.to_lowercase()),
        }
    }
    o
}

const VACIAS: [&str; 34] = [
    "de", "la", "el", "los", "las", "y", "e", "o", "en", "a", "un", "una", "para", "por", "con", "del", "al", "que",
    "mi", "me", "se", "su", "necesito", "busco", "quiero", "empresa", "empresas", "alguien", "quien", "hacer", "sl",
    "sa", "algun", "alguna",
];

pub fn palabras(s: &str) -> Vec<String> {
    normalizar(s).split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(String::from).collect()
}

/// Palabras con contenido; si solo hay vacías se devuelven todas («La O», «El…»).
pub fn utiles(s: &str) -> Vec<String> {
    let p = palabras(s);
    let u: Vec<String> = p.iter().filter(|x| !VACIAS.contains(&x.as_str())).cloned().collect();
    if u.is_empty() { p } else { u }
}

/// ¿Difieren en una sola errata (cambio, falta, sobra o dos letras cruzadas)?
pub fn una_errata(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (c, l) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    if l.len() - c.len() > 1 {
        return false;
    }
    let i = c.iter().zip(l.iter()).take_while(|(x, y)| x == y).count();
    if i == c.len() {
        return true;
    }
    if c.len() == l.len() {
        c[i + 1..] == l[i + 1..]
            || (i + 1 < c.len() && c[i] == l[i + 1] && c[i + 1] == l[i] && c[i + 2..] == l[i + 2..])
    } else {
        c[i..] == l[i + 1..]
    }
}

/// Raíz tosca para que «abogados» encuentre «abogado» y «eventos», «evento».
pub fn raiz(p: &str) -> &str {
    if p.len() > 5 && p.is_ascii() {
        for f in ["es", "s"] {
            if let Some(r) = p.strip_suffix(f) {
                return r;
            }
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tildes_y_vacias() {
        assert_eq!(normalizar("Ingeniería ÑANDÚ"), "ingenieria nandu");
        assert_eq!(utiles("Necesito un abogado para mi empresa"), ["abogado"]);
        assert_eq!(utiles("La O"), ["la", "o"]);
    }
    #[test]
    fn erratas() {
        assert!(una_errata("stratos", "sratos"));
        assert!(una_errata("stratos", "startos"));
        assert!(una_errata("stratos", "stratas"));
        assert!(!una_errata("stratos", "status"));
        assert!(!una_errata("abc", "abcde"));
    }
}
