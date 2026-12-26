//! Paneles, listas y fichas. Todo el HTML sale de aquí, siempre con los datos escapados.
use crate::app::{App, Panel, CLUB};
use crate::dom::*;
use crate::tema::{Tema, FAMILIA};
use antares_nucleo::exportar::url_ficha;
use antares_nucleo::geo::{distancia, legible};
use antares_nucleo::modelo::FAMILIAS;
use antares_nucleo::ruta::longitud;
use std::collections::BTreeMap;

fn color(f: usize) -> String {
    format!("#{:06x}", FAMILIA[f])
}
pub fn icono(n: &str) -> String {
    let d = match n {
        "lupa" => "<circle cx='11' cy='11' r='6.5'/><path d='m16 16 5 5'/>",
        "cerrar" => "<path d='M5 5l14 14M19 5 5 19'/>",
        "luz" => "<circle cx='12' cy='12' r='4'/><path d='M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2'/>",
        "hex" => "<path d='M12 2.8 20 7.4v9.2l-8 4.6-8-4.6V7.4z'/><path d='M12 8v8M8.5 10v4M15.5 10v4'/>",
        "red" => "<circle cx='5' cy='18' r='2.2'/><circle cx='19' cy='16' r='2.2'/><circle cx='13' cy='5' r='2.2'/><path d='M6.5 16.3 12 7M14 7l4 7M7.2 17.8l9.6-1.5'/>",
        "cerca" => "<path d='M12 21s7-6.2 7-11.5A7 7 0 0 0 5 9.500C5 14.800 12 21 12 21z'/><circle cx='12' cy='9.500' r='2.4'/>",
        "norte" => "<path d='M12 3l5 17-5-4-5 4z'/>",
        "casa" => "<path d='M3 20h18M5 20V9l4-3v14M9 20V4l6 3v13M15 20v-9h4v9'/>",
        "mapa" => "<path d='M9 4 3 6.500v13.500l6-2.500 6 2.500 6-2.500V4l-6 2.500z'/><path d='M9 4v13.500M15 6.500V20'/>",
        "play" => "<path d='M7 4.500v15l12-7.500z' fill='currentColor'/>",
        "pausa" => "<path d='M8 5v14M16 5v14'/>",
        "pantalla" => "<rect x='3' y='4' width='18' height='12' rx='1.5'/><path d='M8 20h8M12 16v4'/>",
        "enlace" => "<path d='M12 15V3M8 7l4-4 4 4M5 12v8h14v-8'/>",
        "mas" => "<path d='M12 5v14M5 12h14'/>",
        "ruta" => "<circle cx='6' cy='19' r='2.2'/><circle cx='18' cy='5' r='2.2'/><path d='M8.200 19H16a3.500 3.500 0 0 0 0-7H8a3.500 3.500 0 0 1 0-7h7.800'/>",
        "tiempo" => "<path d='M4 20V13M9 20V9M14 20v-8M19 20V4'/>",
        "estrella" => "<path d='M12 2l2 8 8 2-8 2-2 8-2-8-8-2 8-2z' fill='currentColor' stroke='none'/>",
        _ => "",
    };
    format!("<svg viewBox='0 0 24 24' aria-hidden='true'>{d}</svg>")
}
fn boton(a: &str, ico: &str, t: &str, on: bool) -> String {
    format!("<button data-a='{a}' aria-pressed='{on}' title='{t}' aria-label='{t}'>{}</button>", icono(ico))
}
fn plural(n: usize, a: &str, b: &str) -> String {
    format!("{n} {}", if n == 1 { a } else { b })
}

pub fn montar(a: &mut App) {
    let n = a.dir.empresas.len();
    let loc = a.dir.empresas.iter().map(|e| e.localidad.as_str()).collect::<std::collections::HashSet<_>>().len();
    pon("cifras", &format!("<b>{n}</b> empresas <b>{loc}</b> localidades <b>418.000</b> volúmenes del Catastro"));
    herramientas(a);
    pestanas(a);
    abrir(a, Panel::Empresas);
    ficha(a);
}

pub fn herramientas(a: &App) {
    let luz = match a.tema {
        Tema::Noche => "Cambiar a atardecer",
        Tema::Tarde => "Cambiar a día",
        Tema::Dia => "Cambiar a noche",
    };
    pon("herramientas", &[
        boton("sevilla", "casa", "Ver Sevilla entera", false),
        boton("espana", "mapa", "Ver toda España", false),
        boton("norte", "norte", "Orientar al norte", false),
        boton("tema", "luz", luz, false),
        boton("densidad", "hex", "Mapa de densidad", a.densidad),
        boton("red", "red", "Unir cada empresa con el Club", !a.red),
        boton("presenta", "pantalla", "Modo pantalla: recorre las empresas sin parar", a.presenta.is_some()),
        boton("compartir", "enlace", "Copiar enlace a esta vista", false),
    ].concat());
}

pub fn pestanas(a: &App) {
    let p = |p: Panel, ico: &str, t: &str| {
        format!("<button data-a='panel' data-v='{t}' aria-pressed='{}'>{}<span>{t}</span></button>", a.panel == p, icono(ico))
    };
    let r = if a.ruta.is_empty() { String::new() } else { format!("<i>{}</i>", a.ruta.len()) };
    pon("pestanas", &format!("{}{}{}{}", p(Panel::Empresas, "lupa", "Empresas"), p(Panel::Tiempo, "tiempo", "Cronología"),
        p(Panel::Ruta, "ruta", "Visitas").replace("</button>", &(r + "</button>")), p(Panel::Club, "estrella", "El Club")));
}

/// En el móvil el panel es una hoja: 0 asomada, 1 media, 2 entera.
pub fn hoja(a: &mut App, n: u8) {
    a.hoja = n;
    atributo("panel", "data-hoja", &n.to_string());
}

pub fn abrir(a: &mut App, p: Panel) {
    a.panel = p;
    clase("panel", "ver", true);
    atributo("panel", "data-panel", match p {
        Panel::Empresas => "empresas",
        Panel::Ruta => "ruta",
        Panel::Club => "club",
        Panel::Tiempo => "tiempo",
    });
    if a.movil && a.hoja == 0 && !a.portada {
        hoja(a, 1);
    }
    pestanas(a);
    match p {
        Panel::Ruta => ruta(a),
        Panel::Club => club(a),
        _ => {}
    }
}

fn opciones(a: &App, clave: &str, actual: &str, todas: &str, de: impl Fn(usize) -> Vec<String>, base: &[usize]) -> String {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    for &i in base.iter().filter(|&&i| a.pasa(i, clave)) {
        de(i).into_iter().for_each(|x| *m.entry(x).or_default() += 1);
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
    if !actual.is_empty() && !v.iter().any(|x| x.0 == actual) {
        v.push((actual.into(), 0));
    }
    let o: String = v.iter().map(|(k, n)| format!("<option value=\"{0}\"{1}>{0} ({n})</option>", esc(k), if k == actual { " selected" } else { "" })).collect();
    format!("<select data-f='{clave}' aria-label='{todas}' class='{}'><option value=''>{todas}</option>{o}</select>", if actual.is_empty() { "" } else { "on" })
}

pub fn lista(a: &mut App) {
    atributo("explora", "data-q", if a.f.q.trim().is_empty() && a.f.grupo.is_none() { "" } else { "si" });
    let base = a.encontradas();
    let nc = |c: &str| base.iter().filter(|&&i| a.pasa(i, "clase") && match c { "adheridas" => a.e(i).adherida, "colaboradoras" => a.e(i).colaboradora, _ => true }).count();
    pon("clases", &[("", "Todas"), ("adheridas", "Adheridas"), ("colaboradoras", "Colaboradoras")].iter()
        .map(|(c, t)| format!("<button data-a='clase' data-v='{c}' aria-pressed='{}'>{t} <small>{}</small></button>", a.f.clase == *c, nc(c))).collect::<String>());
    // «Necesito…»: el caso de uso principal, con cuántas empresas responden a cada necesidad.
    let mut nec: BTreeMap<&str, usize> = BTreeMap::new();
    for &i in base.iter().filter(|&&i| a.pasa(i, "nec")) {
        a.e(i).necesidades.iter().for_each(|s| *nec.entry(s).or_default() += 1);
    }
    let mut nec: Vec<_> = nec.into_iter().collect();
    nec.sort_by(|x, y| (y.0 == a.f.nec).cmp(&(x.0 == a.f.nec)).then(y.1.cmp(&x.1)));
    pon("necesito", &nec.iter().map(|(k, n)| format!("<button data-a='nec' data-v=\"{0}\" aria-pressed='{1}'>{0} <small>{n}</small></button>", esc(k), *k == a.f.nec)).collect::<String>());

    let mut fam = [0usize; 9];
    base.iter().filter(|&&i| a.pasa(i, "fam")).for_each(|&i| fam[a.fam[i]] += 1);
    let max = *fam.iter().max().unwrap_or(&1).max(&1);
    let mut orden: Vec<usize> = (0..9).collect();
    orden.sort_by_key(|&k| std::cmp::Reverse(fam[k]));
    pon("familias", &orden.iter().map(|&k| format!(
        "<button data-a='fam' data-v='{k}' aria-pressed='{}' style='--c:{};--p:{:.0}%'{}><span>{}</span><small>{}</small></button>",
        a.f.fam == Some(k), color(k), fam[k] as f64 / max as f64 * 100.0, if fam[k] == 0 { " disabled" } else { "" }, FAMILIAS[k], fam[k])).collect::<String>());

    let ofertas = base.iter().filter(|&&i| a.e(i).oferta.is_some()).count();
    pon("selectores", &format!("{}{}{}{}",
        opciones(a, "loc", &a.f.loc, "Toda localidad", |i| vec![a.e(i).localidad.clone()], &base),
        opciones(a, "cat", &a.f.cat, "Toda actividad", |i| a.e(i).categorias.clone(), &base),
        opciones(a, "amb", &a.f.amb, "Todo ámbito", |i| a.e(i).ambito.clone(), &base),
        if ofertas > 0 || a.f.oferta { format!("<button data-a='oferta' aria-pressed='{}'>Con oferta para socios <small>{ofertas}</small></button>", a.f.oferta) } else { String::new() }));

    let n = a.visibles.len();
    let titulo = match a.f.grupo {
        Some(g) => format!("{} en este edificio", plural(n, "empresa", "empresas")).replace("0 empresas", "Ninguna") + &format!("<small>{}</small>", esc(&a.e(a.grupos[g].miembros[0]).direccion)),
        None if a.f.vacio() => format!("Las {n} empresas del Club"),
        None => match n {
            0 => "Ninguna empresa encaja".into(),
            1 => "1 empresa".into(),
            _ => format!("{n} empresas"),
        },
    };
    let limpia = if a.f.vacio() { String::new() } else { "<button data-a='limpiar' class='texto'>Quitar filtros</button>".into() };
    let yo = if a.yo.is_some() { "Ordenadas por distancia" } else { "Cerca de mí" };
    pon("resumen", &format!("<h2>{titulo}</h2><div>{limpia}<button data-a='cerca' class='texto' aria-pressed='{}'>{}{yo}</button></div>", a.yo.is_some(), icono("cerca")));

    let orden = if a.f.q.trim().is_empty() && a.yo.is_none() { a.por_nombre() } else { a.visibles.clone() };
    let filas: String = orden.iter().map(|&i| fila(a, i, "")).collect();
    let nada = "<li class='nada'><p>Prueba con otra palabra: un servicio («catering»), una actividad («abogados») o una localidad.</p><button data-a='limpiar'>Ver todas</button></li>";
    pon("lista", if n == 0 { nada } else { &filas });
    if let Some(l) = el("cuerpo") {
        l.set_scroll_top(0);
    }
}

fn fila(a: &App, i: usize, nota: &str) -> String {
    let e = a.e(i);
    let km = a.yo.map(|(x, y)| format!("<em>{}</em>", legible(distancia(x, y, e.lat, e.lon)))).unwrap_or_default();
    let sub = if nota.is_empty() { format!("{} · {}", esc(&e.localidad), esc(&e.sector)) } else { nota.to_string() };
    format!("<li><button data-a='ver' data-v='{i}' style='--c:{}'><b>{} {}</b><span>{sub}</span>{km}</button></li>", color(a.fam[i]), esc(&e.nombre), if e.colaboradora { "<i class='col'>Colaboradora</i>" } else { "" })
}

fn texto_mas(larga: bool) -> &'static str {
    if larga { "Ver menos" } else { "Ver más" }
}
/// Despliega o recoge la ficha sin rehacerla: el foco se queda en el botón.
pub fn desplegar(a: &mut App) {
    a.larga = !a.larga;
    clase("ficha", "larga", a.larga);
    if let Some(b) = doc().query_selector("#ficha .despliega").ok().flatten() {
        b.set_text_content(Some(texto_mas(a.larga)));
        let _ = b.set_attribute("aria-expanded", if a.larga { "true" } else { "false" });
    }
    if let Some(f) = el("ficha") {
        f.set_scroll_top(0);
    }
}

pub fn ficha(a: &mut App) {
    let Some(i) = a.sel else {
        clase("ficha", "ver", false);
        clase("raiz", "con-ficha", false);
        atributo("ficha", "inert", "");
        return;
    };
    let e = a.e(i);
    let mut h = format!("<button class='cierra' data-a='soltar' aria-label='Cerrar la ficha'>{}</button><header style='--c:{}'>", icono("cerrar"), color(a.fam[i]));
    if !e.logo.is_empty() {
        h += &format!("<img src=\"{}\" alt='' referrerpolicy='no-referrer' loading='lazy'>", esc(&e.logo));
    }
    h += &format!("<h2>{}</h2><p class='sector'>{}{}</p>", esc(&e.nombre), esc(&e.sector),
        if e.colaboradora { format!(" <i class='col'>{}</i>", antares_nucleo::exportar::vinculo(e)) } else { String::new() });
    if let Some(m) = e.alta_legible() {
        h += &format!("<p class='desde'><b>{}</b><span>En el directorio desde {m}</span></p>", e.anio_alta().unwrap_or(0));
    }
    h += "</header>";
    let en_ruta = a.ruta.contains(&i);
    if !e.resumen.is_empty() {
        h += &format!("<p class='intro'>{}</p>", esc(&e.resumen));
    }
    h += "<div class='acciones'>";
    if !e.web.is_empty() {
        h += &format!("<a class='fuerte' href=\"{}\" target='_blank' rel='noopener noreferrer'>Visitar web</a>", esc(&e.web));
    }
    h += &format!("<a href='https://www.google.com/maps/dir/?api=1&amp;destination={:.6},{:.6}' target='_blank' rel='noopener noreferrer'>Cómo llegar</a>", e.lat, e.lon);
    h += &format!("<button data-a='ruta' data-v='{i}' aria-pressed='{en_ruta}'>{}</button></div>", if en_ruta { "Quitar de visitas" } else { "Añadir a visitas" });
    // Primero una tarjeta que deja ver el mapa; el resto, a petición.
    h += &format!("<button class='despliega' data-a='mas' aria-expanded='{0}' aria-controls='mas'>{1}</button><div id='mas'>", a.larga, texto_mas(a.larga));
    if let Some(o) = &e.oferta {
        h += &format!("<a class='oferta' href='{}' target='_blank' rel='noopener noreferrer'><small>Oferta en el directorio</small>{}</a>", url_ficha(&e.slug), esc(o));
    }
    let chips = |t: &str, l: &[String], ac: &str| {
        if l.is_empty() {
            return String::new();
        }
        format!("<section><h3>{t}</h3><div class='chips'>{}</div></section>", l.iter().map(|s| format!("<button data-a='{ac}' data-v=\"{0}\">{0}</button>", esc(s))).collect::<String>())
    };
    h += &chips("Te ayuda a", &e.necesidades, "nec");
    h += &chips("Actividad", &e.categorias, "cat");
    h += &chips("Servicios", &e.servicios, "busca");
    h += "<section><h3>Sede</h3><dl>";
    let mut dato = |k: &str, v: String| {
        if !v.is_empty() {
            h += &format!("<dt>{k}</dt><dd>{}</dd>", esc(&v));
        }
    };
    dato("Dirección", e.direccion.clone());
    dato("Localidad", if e.provincia.is_empty() || e.provincia == e.localidad { e.localidad.clone() } else { format!("{} ({})", e.localidad, e.provincia) });
    if e.aprox {
        dato("Posición", "Aproximada: el directorio no indica la calle".into());
    }
    let km = distancia(CLUB.0, CLUB.1, e.lat, e.lon);
    dato("Hasta el Club", if km < 60.0 { "En la propia Torre Sevilla".into() } else { format!("{} en línea recta", legible(km)) });
    dato("Trabaja con", e.clientes.join(", "));
    dato("Ámbito", e.ambito.join(", "));
    dato("Modalidad", e.modalidad.clone());
    dato("Constituida en", e.desde.map(|d| d.to_string()).unwrap_or_default());
    dato("Tipo de socio", e.tipos.join(", "));
    dato("CIF", e.cif.clone());
    h += "</dl></section>";
    if !e.redes.is_empty() {
        h += &format!("<section><h3>Redes</h3><div class='chips'>{}</div></section>", e.redes.iter().map(|r| format!("<a href=\"{}\" target='_blank' rel='noopener noreferrer'>{}</a>", esc(&r.url), esc(&r.tipo))).collect::<String>());
    }
    let otras: String = a.grupos[e.grupo as usize].miembros.iter().filter(|&&j| j != i).map(|&j| fila(a, j, "")).collect();
    if !otras.is_empty() {
        h += &format!("<section><h3>En el mismo edificio</h3><ul class='filas'>{otras}</ul></section>");
    }
    let sug = |t: &str, sub: &str, v: Vec<antares_nucleo::afinidad::Sugerencia>, dist: bool| {
        if v.is_empty() {
            return String::new();
        }
        let f: String = v.iter().map(|(j, _, m)| {
            let x = a.e(*j);
            let km = if dist { format!(" · a {}", legible(distancia(e.lat, e.lon, x.lat, x.lon))) } else { String::new() };
            fila(a, *j, &format!("{}{km}", esc(m)))
        }).collect();
        format!("<section><h3>{t}</h3><p class='nota'>{sub}</p><ul class='filas'>{f}</ul></section>")
    };
    h += &sug("Con quién tomarse un café", "Socias cercanas de otro sector que cubren lo que esta no ofrece.", a.afin.complementarias(&a.dir.empresas, i, 4), true);
    h += &sug("Ofrecen algo parecido", "Para comparar presupuestos o sumar fuerzas.", a.afin.parecidas(&a.dir.empresas, i, 4), false);
    h += &format!("<p class='fuente'><a href='{}' target='_blank' rel='noopener noreferrer'>Ficha oficial en la web de la Cámara</a></p></div>", url_ficha(&e.slug));
    pon("ficha", &h);
    if let Some(f) = el("ficha") {
        f.set_scroll_top(0);
        let _ = f.remove_attribute("inert");
    }
    clase("ficha", "larga", a.larga);
    clase("ficha", "ver", true);
    clase("raiz", "con-ficha", true);
}

pub fn tiempo(a: &App) {
    let (a0, a1) = a.anios;
    let mut tot: BTreeMap<u16, (usize, usize)> = (a0..=a1).map(|y| (y, (0, 0))).collect();
    let base = a.encontradas();
    let (mut sin, mut acum) = (0, 0);
    for &i in base.iter().filter(|&&i| a.pasa(i, "hasta")) {
        match a.e(i).anio_alta() {
            Some(y) => {
                if let Some(t) = tot.get_mut(&y) {
                    t.0 += 1;
                }
                acum += usize::from(a.f.hasta.is_none_or(|h| y <= h));
            }
            None => sin += 1,
        }
    }
    let max = tot.values().map(|t| t.0).max().unwrap_or(1).max(1);
    let barras: String = tot.iter().map(|(y, t)| {
        let on = a.f.hasta.is_none_or(|h| *y <= h);
        format!("<button data-a='anio' data-v='{y}' class='{}{}' style='--h:{:.1}%' aria-label='{y}: {}' title='{y}: {}'><i></i>{}</button>", if on { "on" } else { "" },
            if a.f.hasta == Some(*y) { " es" } else { "" }, t.0 as f64 / max as f64 * 100.0, plural(t.0, "alta", "altas"), plural(t.0, "alta", "altas"),
            if a1 - a0 < 15 || y % 5 == 0 { format!("<span>{y}</span>") } else { String::new() })
    }).collect();
    let rot = match a.f.hasta {
        Some(h) => format!("<b>{h}</b><span>{} de las actuales ya tenían ficha</span>", plural(acum, "empresa", "empresas")),
        None => format!("<b>{a0}–{a1}</b><span>alta en el directorio{}</span>", if sin > 0 { format!("; {sin} sin fecha") } else { String::new() }),
    };
    pon("tiempo", &format!("<button class='play' data-a='play' aria-label='{}'>{}</button><div class='rot'>{rot}</div><div class='barras'>{barras}</div>{}",
        if a.reproduce.is_some() { "Parar" } else { "Reproducir la cronología" }, icono(if a.reproduce.is_some() { "pausa" } else { "play" }),
        if a.f.hasta.is_some() && a.reproduce.is_none() { "<button class='texto' data-a='anio' data-v='0'>Todas</button>" } else { "" }));
}

pub fn ruta(a: &App) {
    let mut h = String::from("<h2>Ronda de visitas</h2>");
    if a.ruta.is_empty() {
        h += "<p>Elige empresas en el mapa o en la lista y pulsa «Añadir a visitas». Aquí se ordenan para recorrer los menos kilómetros posibles.</p><button data-a='ruta-ejemplo'>Proponer una ronda con las cinco más próximas al centro del mapa</button>";
        return pon("vista", &h);
    }
    let p: Vec<(f64, f64)> = a.yo.into_iter().chain(a.ruta.iter().map(|&i| (a.e(i).lat, a.e(i).lon))).collect();
    let m = longitud(&p, &(0..p.len()).collect::<Vec<_>>());
    h += &format!("<p class='grande'><b>{}</b> en línea recta, {}{}</p><ol class='paradas'>", legible(m), plural(a.ruta.len(), "parada", "paradas"), if a.yo.is_some() { " desde tu posición" } else { "" });
    for (n, &i) in a.ruta.iter().enumerate() {
        let d = if n == 0 && a.yo.is_none() { "Salida".into() } else { let k = n + usize::from(a.yo.is_some()); format!("a {}", legible(distancia(p[k - 1].0, p[k - 1].1, p[k].0, p[k].1))) };
        h += &format!("<li><button data-a='ver' data-v='{i}'><b>{}</b><span>{d} · {}</span></button><button data-a='ruta' data-v='{i}' aria-label='Quitar {}'>{}</button></li>", esc(&a.e(i).nombre), esc(&a.e(i).direccion), esc(&a.e(i).nombre), icono("cerrar"));
    }
    h += "</ol><div class='acciones'>";
    if a.ruta.len() > 2 {
        h += "<button data-a='ordenar' class='fuerte'>Ordenar por cercanía</button>";
    }
    let c = |i: usize| format!("{:.6},{:.6}", p[i].0, p[i].1);
    if p.len() > 1 {
        let medio: Vec<String> = (1..p.len() - 1).map(c).collect();
        h += &format!("<a href='https://www.google.com/maps/dir/?api=1&amp;origin={}&amp;destination={}{}' target='_blank' rel='noopener noreferrer'>Navegar con Google Maps</a>", c(0), c(p.len() - 1),
            if medio.is_empty() { String::new() } else { format!("&amp;waypoints={}", medio.join("%7C")) });
    }
    h += "<button data-a='compartir'>Copiar enlace</button><button data-a='ruta-vaciar' class='texto'>Vaciar</button></div>";
    pon("vista", &h);
}

pub fn club(a: &App) {
    let es = &a.dir.empresas;
    let cuenta = |f: &dyn Fn(usize) -> Vec<String>| {
        let mut m: BTreeMap<String, usize> = BTreeMap::new();
        (0..es.len()).for_each(|i| f(i).into_iter().for_each(|k| *m.entry(k).or_default() += 1));
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
        v
    };
    let barras = |v: &[(String, usize)], ac: &str, n: usize| -> String {
        let max = v.first().map_or(1, |x| x.1).max(1) as f64;
        format!("<div class='tabla'>{}</div>", v.iter().take(n).map(|(k, n)| format!("<button data-a='{ac}' data-v=\"{0}\" style='--p:{1:.0}%'><span>{0}</span><small>{n}</small></button>", esc(k), *n as f64 / max * 100.0)).collect::<String>())
    };
    let sev = es.iter().filter(|e| e.provincia == "Sevilla" || e.localidad == "Sevilla").count();
    let cerca = es.iter().filter(|e| distancia(CLUB.0, CLUB.1, e.lat, e.lon) < 5000.0).count();
    let nuevas = es.iter().filter(|e| e.anio_alta() == Some(a.anios.1)).count();
    let rotulo = format!("con ficha nueva en {}", a.anios.1);
    let mut h = String::from("<h2>El Club en cifras</h2><div class='kpi'>");
    for (n, t) in [(es.iter().filter(|e| e.adherida).count(), "empresas adheridas"), (es.iter().filter(|e| e.colaboradora).count(), "empresas colaboradoras"), (sev, "con sede en Sevilla y su provincia"), (cerca, "a menos de 5 km de Torre Sevilla"), (nuevas, rotulo.as_str())] {
        h += &format!("<p><b>{n}</b>{t}</p>");
    }
    let mut ult: Vec<usize> = (0..es.len()).collect();
    ult.sort_by(|&x, &y| es[y].alta.cmp(&es[x].alta).then(x.cmp(&y)));
    h += "</div><h3>Últimas en llegar al directorio</h3><ul class='filas'>";
    h += &ult.iter().take(6).map(|&i| fila(a, i, &format!("{} · {}", es[i].alta_legible().unwrap_or_default(), esc(&es[i].localidad)))).collect::<String>();
    h += "</ul><h3>En qué ayudan</h3>";
    h += &barras(&cuenta(&|i| es[i].necesidades.clone()), "nec", 12);
    h += "<h3>A qué se dedican</h3>";
    h += &barras(&cuenta(&|i| es[i].categorias.clone()), "cat", 18);
    h += "<h3>Dónde están</h3>";
    h += &barras(&cuenta(&|i| vec![es[i].localidad.clone()]), "loc", 10);
    h += &format!("<h3>Sedes de referencia</h3><div class='chips'><button data-a='lugar' data-v='{},{}'>Club: Torre Sevilla</button><button data-a='lugar' data-v='37.383902,-5.992800'>Cámara: plaza de la Contratación, 8</button></div>", CLUB.0, CLUB.1);
    h += &format!("<h3>Llévate los datos</h3><p>Se descarga lo que tengas filtrado ahora: {}.</p><div class='acciones'><button data-a='csv'>Excel (CSV)</button><button data-a='geojson'>QGIS (GeoJSON)</button></div>", plural(a.visibles.len(), "empresa", "empresas"));
    h += &format!("<h3>Web no oficial</h3><p>Proyecto personal e independiente de Juanma Quijada. No pertenece a la Cámara de Comercio de Sevilla ni al Club Cámara Antares, que no lo han encargado ni revisado. Los datos salen de su directorio público de <a href='{}' target='_blank' rel='noopener noreferrer'>adheridas</a> y <a href='{}' target='_blank' rel='noopener noreferrer'>colaboradoras</a>, consultado el {}. Marcas y logotipos son de sus dueños.</p>
      <p>La Cámara no publica cuándo entró cada empresa en el Club. La cronología usa el día en que se publicó su ficha, que es una aproximación: 43 se cargaron de golpe el 26/01/2016 y las bajas no constan. El «Desde» del directorio se muestra como año de constitución. La posición es la del directorio, con varias corregidas a mano; puede fallar en polígonos y carreteras.</p>
      <p>Edificios: Dirección General del Catastro (altura estimada por plantas) y OpenStreetMap. Calles, agua y parques: © colaboradores de OpenStreetMap, ODbL. Límites: Natural Earth.</p>
      <p>Sin cookies ni analítica. Tu ubicación, si la das, no sale del navegador. Al abrir una ficha, el logotipo se carga desde la web de la Cámara.</p>
      <p>Hecho en Rust y WebAssembly. <a href='https://github.com/juaquicar/ccamantares' target='_blank' rel='noopener noreferrer'>Código en GitHub</a>, licencia AGPL-3.0. ¿Un dato mal? <a href='https://github.com/juaquicar/ccamantares/issues' target='_blank' rel='noopener noreferrer'>Avisa aquí</a>.</p>",
      esc(&a.dir.fuente), esc(&a.dir.fuente_colaboradoras), a.dir.capturado.split('-').rev().collect::<Vec<_>>().join("/"));
    pon("vista", &h);
}
