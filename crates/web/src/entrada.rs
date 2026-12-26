//! Ratón, dedos, teclado y botones.
use crate::app::{ahora, con, espana, general, App, Panel};
use crate::camara::Camara;
use crate::dom::*;
use crate::interfaz::{self, abrir, hoja};
use antares_nucleo::exportar::{a_csv, a_geojson};
use antares_nucleo::geo::{a_mundo, distancia};
use antares_nucleo::ruta::ordenar;
use wasm_bindgen::{closure::Closure, JsCast};
use web_sys::{Event, HtmlElement, HtmlInputElement, HtmlSelectElement, KeyboardEvent, MouseEvent, PointerEvent, WheelEvent};

fn ndc(a: &App, x: f64, y: f64) -> (f64, f64) {
    let (w, h) = a.tamano();
    (x / w * 2.0 - 1.0, 1.0 - y / h * 2.0)
}

pub fn escuchar() {
    let Some(mapa) = el("mapa") else { return };
    let d = doc();
    oye(&mapa, "contextmenu", |e: Event| e.prevent_default());
    oye(&mapa, "webglcontextlost", |e: Event| {
        e.prevent_default();
        con(|a| a.avisar("El móvil ha liberado la gráfica. Recarga la página para seguir."));
    });

    oye(&mapa, "pointerdown", |e: PointerEvent| {
        if let Some(c) = el("mapa") {
            let _ = c.set_pointer_capture(e.pointer_id());
            let _ = c.focus();
        }
        con(|a| {
            a.tocar();
            a.inercia = (0.0, 0.0);
            let p = (e.offset_x() as f64, e.offset_y() as f64);
            a.punteros.insert(e.pointer_id(), p);
            a.movido = a.punteros.len() > 1;
            a.pulsado = Some((p.0, p.1, ahora()));
            a.rota = e.button() == 2 || e.ctrl_key() || e.shift_key();
        });
    });
    oye(&mapa, "pointermove", |e: PointerEvent| {
        con(|a| {
            let q = (e.offset_x() as f64, e.offset_y() as f64);
            let Some(&p) = a.punteros.get(&e.pointer_id()) else {
                if e.pointer_type() == "mouse" {
                    let g = a.que_hay(q.0, q.1, 16.0);
                    if g != a.encima {
                        a.encima = g;
                        a.ultima = ahora();
                        clase("mapa", "mano", g.is_some());
                    }
                }
                return;
            };
            if !a.movido {
                let (x, y, _) = a.pulsado.unwrap_or((q.0, q.1, 0.0));
                if (q.0 - x).hypot(q.1 - y) < if e.pointer_type() == "mouse" { 4.0 } else { 9.0 } {
                    return;
                }
                a.movido = true;
                a.punteros.insert(e.pointer_id(), q);
                return;
            }
            a.ultima = ahora();
            if a.punteros.len() == 1 {
                a.punteros.insert(e.pointer_id(), q);
                if a.rota {
                    a.cam.rumbo += (q.0 - p.0) * 0.006;
                    a.cam.altura += (q.1 - p.1) * 0.005;
                    a.cam.acota();
                } else {
                    arrastra(a, p, q, e.time_stamp());
                }
            } else {
                // Dos dedos: pellizco, giro, y en paralelo hacia arriba o abajo, inclinación.
                let Some(&o) = a.punteros.iter().find(|x| *x.0 != e.pointer_id()).map(|x| x.1) else { return };
                a.punteros.insert(e.pointer_id(), q);
                let (d0, d1) = ((p.0 - o.0).hypot(p.1 - o.1).max(20.0), (q.0 - o.0).hypot(q.1 - o.1).max(20.0));
                let g = (q.1 - o.1).atan2(q.0 - o.0) - (p.1 - o.1).atan2(p.0 - o.0);
                let g = g.sin().atan2(g.cos());
                let c = ndc(a, (q.0 + o.0) / 2.0, (q.1 + o.1) / 2.0);
                a.acercar(d0 / d1, c);
                a.cam.rumbo -= g;
                if (q.0 - o.0).abs() > (q.1 - o.1).abs() * 1.3 {
                    a.cam.altura += (q.1 - p.1) * 0.0045;
                }
                a.cam.acota();
            }
        });
    });
    let suelta = |e: PointerEvent| {
        con(|a| {
            let habia = a.punteros.remove(&e.pointer_id()).is_some();
            if !habia {
                return;
            }
            if !a.punteros.is_empty() {
                a.movido = true;
                a.inercia = (0.0, 0.0);
                return;
            }
            let Some((x, y, t)) = a.pulsado.take() else { return };
            if e.type_() == "pointercancel" || a.movido {
                if a.rota || ahora() - a.ultima > 60.0 || a.calma {
                    a.inercia = (0.0, 0.0);
                }
                return;
            }
            a.inercia = (0.0, 0.0);
            if ahora() - t > 600.0 {
                return;
            }
            if a.portada {
                return a.entrar();
            }
            match a.que_hay(x, y, if e.pointer_type() == "mouse" { 18.0 } else { 30.0 }) {
                Some(g) => a.pulsar_grupo(g),
                None if a.sel.is_some() => a.soltar(),
                None if a.f.grupo.is_some() => {
                    a.f.grupo = None;
                    a.filtrar();
                }
                None => {}
            }
        });
    };
    oye(&mapa, "pointerup", suelta);
    oye(&mapa, "pointercancel", suelta);
    oye(&mapa, "dblclick", |e: MouseEvent| {
        con(|a| {
            a.zoom_en = ndc(a, e.offset_x() as f64, e.offset_y() as f64);
            a.zoom -= 0.8;
        });
    });
    oye(&mapa, "wheel", |e: WheelEvent| {
        e.prevent_default();
        con(|a| {
            if a.portada {
                return a.entrar();
            }
            a.tocar();
            let k = if e.delta_mode() == 1 { 28.0 } else { 1.0 } * if e.ctrl_key() { 0.009 } else { 0.0014 };
            a.zoom_en = ndc(a, e.offset_x() as f64, e.offset_y() as f64);
            a.zoom = (a.zoom + e.delta_y() * k).clamp(-2.5, 2.5);
        });
    });

    oye(&d, "click", |e: MouseEvent| {
        if let Some((k, v, _)) = accion(e.target()) {
            con(|a| pulsa(a, &k, &v));
        }
    });
    oye(&d, "input", |e: Event| {
        let Some(t) = e.target() else { return };
        if let Some(i) = t.dyn_ref::<HtmlInputElement>().filter(|i| i.id() == "busca") {
            let v = i.value();
            con(|a| {
                a.entrar();
                a.f.q = v;
                a.f.grupo = None;
                if a.panel != Panel::Empresas || a.hoja == 0 {
                    abrir(a, Panel::Empresas);
                }
                a.filtrar();
            });
        }
    });
    oye(&d, "change", |e: Event| {
        // Intro en el buscador: el mapa encuadra lo encontrado.
        if e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).is_some_and(|i| i.id() == "busca") {
            con(|a| if a.sel.is_none() && !a.f.q.trim().is_empty() { a.encuadrar() });
            return;
        }
        if let Some(s) = e.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) {
            let (k, v) = (s.get_attribute("data-f").unwrap_or_default(), s.value());
            con(|a| {
                match k.as_str() {
                    "loc" => a.f.loc = v,
                    "cat" => a.f.cat = v,
                    "amb" => a.f.amb = v,
                    _ => return,
                }
                a.filtrar();
                a.encuadrar();
            });
        }
    });
    // Un logotipo que no carga desaparece sin dejar el icono roto.
    oye(&d, "error", |e: Event| {
        if let Some(i) = e.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()).filter(|i| i.tag_name() == "IMG") {
            i.set_hidden(true);
        }
    });
    oye(&d, "keydown", teclado);
    if let Some(asa) = el("asa") {
        asidero(&asa);
    }
}

fn arrastra(a: &mut App, p: (f64, f64), q: (f64, f64), t: f64) {
    let (n0, n1) = (ndc(a, p.0, p.1), ndc(a, q.0, q.1));
    let asp = a.aspecto();
    let (dx, dy) = match (a.cam.suelo(n0.0, n0.1, asp), a.cam.suelo(n1.0, n1.1, asp)) {
        (Some(x), Some(y)) if x.0.hypot(x.1) < a.cam.dist * 6.0 => (x.0 - y.0, x.1 - y.1),
        _ => {
            // Cerca del horizonte: arrastre proporcional.
            let k = a.cam.dist * 0.0016;
            let (s, c) = a.cam.rumbo.sin_cos();
            let (x, y) = (-(q.0 - p.0) * k, (q.1 - p.1) * k);
            (x * c + y * s, -x * s + y * c)
        }
    };
    let tope = a.cam.dist * 0.6;
    let (dx, dy) = (dx.clamp(-tope, tope), dy.clamp(-tope, tope));
    a.cam.x += dx;
    a.cam.y += dy;
    a.cam.acota();
    let _ = t;
    a.inercia = (a.inercia.0 * 0.6 + dx / 16.0 * 0.4, a.inercia.1 * 0.6 + dy / 16.0 * 0.4);
}

/// Asa de la hoja en el móvil: arrastrar para subir o bajar, tocar para alternar.
fn asidero(asa: &HtmlElement) {
    use std::{cell::Cell, rc::Rc};
    let ini: Rc<Cell<Option<(f64, f64)>>> = Rc::default();
    let (i1, i2, i3) = (ini.clone(), ini.clone(), ini);
    oye(asa, "pointerdown", move |e: PointerEvent| {
        if let (Some(p), Some(x)) = (el("panel"), el("asa")) {
            let _ = x.set_pointer_capture(e.pointer_id());
            i1.set(Some((e.client_y() as f64, p.get_bounding_client_rect().top())));
            clase("panel", "arrastra", true);
        }
    });
    oye(asa, "pointermove", move |e: PointerEvent| {
        if let (Some((y, t)), Some(p)) = (i2.get(), el("panel")) {
            let _ = p.style().set_property("top", &format!("{}px", (t + e.client_y() as f64 - y).max(8.0)));
        }
    });
    let fin = move |e: PointerEvent| {
        let Some((y, _)) = i3.take() else { return };
        clase("panel", "arrastra", false);
        if let Some(p) = el("panel") {
            let _ = p.style().remove_property("top");
        }
        let d = e.client_y() as f64 - y;
        con(|a| {
            let n = if d < -40.0 { a.hoja + if d < -260.0 { 2 } else { 1 } } else if d > 40.0 { a.hoja.saturating_sub(if d > 260.0 { 2 } else { 1 }) } else if a.hoja == 0 { 1 } else { 0 };
            hoja(a, n.min(2));
        });
    };
    oye(asa, "pointerup", fin.clone());
    oye(asa, "pointercancel", fin);
}

fn teclado(e: KeyboardEvent) {
    let t = e.target().and_then(|t| t.dyn_into::<HtmlElement>().ok());
    let escribe = t.as_ref().is_some_and(|t| ["INPUT", "SELECT", "TEXTAREA"].contains(&t.tag_name().as_str()));
    if e.key() == "Escape" {
        if let Some(t) = t.filter(|_| escribe) {
            let _ = t.blur();
        }
        con(|a| {
            if a.portada {
                a.entrar();
            } else if a.sel.is_some() {
                a.soltar();
            } else if !a.f.vacio() {
                pulsa(a, "limpiar", "");
            }
        });
        return;
    }
    if escribe || e.ctrl_key() || e.meta_key() || e.alt_key() {
        return;
    }
    if e.key() == "/" {
        e.prevent_default();
        con(|a| a.entrar());
        if let Some(b) = el("busca") {
            let _ = b.focus();
        }
        return;
    }
    let en_mapa = t.is_none_or(|t| t.id() == "mapa" || t.tag_name() == "BODY");
    con(|a| {
        let (s, c) = a.cam.rumbo.sin_cos();
        let paso = a.cam.dist * 0.10;
        let mut anda = |x: f64, y: f64| {
            a.cam.x += (x * c + y * s) * paso;
            a.cam.y += (y * c - x * s) * paso;
        };
        match e.key().as_str() {
            "ArrowUp" if en_mapa => anda(0.0, 1.0),
            "ArrowDown" if en_mapa => anda(0.0, -1.0),
            "ArrowLeft" if en_mapa => anda(-1.0, 0.0),
            "ArrowRight" if en_mapa => anda(1.0, 0.0),
            "+" => (a.zoom_en, a.zoom) = ((a.cam.dx, a.cam.dy), a.zoom - 0.35),
            "-" => (a.zoom_en, a.zoom) = ((a.cam.dx, a.cam.dy), a.zoom + 0.35),
            "q" => a.cam.rumbo -= 0.12,
            "e" => a.cam.rumbo += 0.12,
            "t" => return pulsa(a, "tema", ""),
            "d" => return pulsa(a, "densidad", ""),
            _ => return,
        }
        a.tocar();
        a.cam.acota();
    });
}

fn alterna(s: &mut String, v: &str) {
    if s == v { s.clear() } else { *s = v.into() }
}

fn pulsa(a: &mut App, k: &str, v: &str) {
    a.ultima = ahora();
    let filtrado = |a: &mut App| {
        a.f.grupo = None;
        if a.sel.is_some() {
            a.soltar();
        }
        abrir(a, Panel::Empresas);
        a.filtrar();
        a.encuadrar();
        if let Some(l) = el("necesito") {
            l.set_scroll_left(0);
        }
    };
    match k {
        "entrar" => a.entrar(),
        "mas" => interfaz::desplegar(a),
        "panel" => {
            let p = match v {
                "Visitas" => Panel::Ruta,
                "El Club" => Panel::Club,
                "Cronología" => Panel::Tiempo,
                _ => Panel::Empresas,
            };
            if a.sel.is_some() && a.movil {
                a.soltar();
            }
            // Tocar la pestaña abierta la recoge.
            if a.movil && a.panel == p && a.hoja > 0 {
                hoja(a, 0);
            } else {
                abrir(a, p);
            }
        }
        "ver" => {
            if let Some(i) = v.parse().ok().filter(|i| *i < a.dir.empresas.len()) {
                a.presenta = None;
                a.elegir(i, true);
            }
        }
        "soltar" => a.soltar(),
        "nec" => {
            alterna(&mut a.f.nec, v);
            filtrado(a);
        }
        "cat" => {
            alterna(&mut a.f.cat, v);
            filtrado(a);
        }
        "loc" => {
            alterna(&mut a.f.loc, v);
            filtrado(a);
        }
        "busca" => {
            if let Some(i) = el("busca").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
                i.set_value(v);
            }
            a.f.q = v.into();
            filtrado(a);
        }
        "fam" => {
            let n = v.parse().ok();
            a.f.fam = if a.f.fam == n { None } else { n };
            filtrado(a);
        }
        "clase" => {
            a.f.clase = v.into();
            filtrado(a);
        }
        "oferta" => {
            a.f.oferta = !a.f.oferta;
            filtrado(a);
        }
        "limpiar" => {
            a.f = Default::default();
            if let Some(i) = el("busca").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
                i.set_value("");
            }
            a.reproduce = None;
            a.filtrar();
            a.volar(general(a.movil));
        }
        "anio" => {
            a.reproduce = None;
            a.f.hasta = v.parse().ok().filter(|y| *y > 0 && Some(*y) != a.f.hasta);
            a.filtrar();
        }
        "play" => {
            if a.reproduce.take().is_none() {
                if a.sel.is_some() {
                    a.soltar();
                }
                a.densidad = false;
                interfaz::herramientas(a);
                a.f.hasta = Some(a.anios.0);
                a.reproduce = Some(ahora() + 1500.0);
                a.volar(general(a.movil));
            }
            a.filtrar();
        }
        "tema" => {
            a.tema = a.tema.siguiente();
            a.aplicar_tema();
        }
        "densidad" => {
            a.densidad = !a.densidad;
            if a.densidad {
                if a.sel.is_some() {
                    a.soltar();
                }
                a.avisar("Cuanto más alta la columna, más empresas. Acércate y los hexágonos se afinan.");
                a.volar(Camara { dist: a.cam.dist.max(6000.0), altura: 0.72, ..a.cam });
            }
            interfaz::herramientas(a);
        }
        "red" => {
            a.red = !a.red;
            interfaz::herramientas(a);
        }
        "sevilla" => {
            a.entrar();
            a.gira = false;
            a.volar(general(a.movil));
        }
        "espana" => {
            a.entrar();
            a.gira = false;
            a.volar(Camara { dist: if a.movil { 2_300_000.0 } else { 1_600_000.0 }, ..espana() });
        }
        "norte" => a.volar(Camara { rumbo: 0.0, ..a.cam }),
        "lugar" => {
            if let Some((x, y)) = v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                let (x, y) = a_mundo(x, y);
                if a.movil {
                    hoja(a, 0);
                }
                a.ir_a_punto(x, y, 60.0);
            }
        }
        "presenta" => {
            if a.presenta.take().is_none() {
                a.entrar();
                a.presenta = Some(ahora());
                a.avisar("Modo pantalla: una empresa cada once segundos. Toca el mapa para parar.");
            }
            interfaz::herramientas(a);
        }
        "cerca" => {
            if a.yo.take().is_some() {
                a.filtrar();
            } else {
                situar();
            }
        }
        "ruta" => {
            if let Some(i) = v.parse::<usize>().ok().filter(|i| *i < a.dir.empresas.len()) {
                if let Some(k) = a.ruta.iter().position(|x| *x == i) {
                    a.ruta.remove(k);
                } else if a.ruta.len() >= 9 {
                    a.avisar("Nueve paradas es el máximo que admite Google Maps en un recorrido.");
                } else {
                    a.ruta.push(i);
                    let n = a.ruta.len();
                    a.avisar(&if n == 1 { "Añadida. Suma otra para trazar el recorrido.".to_string() } else { format!("Añadida. Ya son {n} visitas.") });
                }
                rutas(a);
                interfaz::ficha(a);
            }
        }
        "ruta-ejemplo" => {
            let (la, lo) = a.yo.unwrap_or_else(|| a.centro());
            let mut v = a.visibles.clone();
            v.sort_by(|&x, &y| distancia(la, lo, a.e(x).lat, a.e(x).lon).total_cmp(&distancia(la, lo, a.e(y).lat, a.e(y).lon)));
            v.truncate(5);
            a.ruta = v;
            ordena(a);
        }
        "ordenar" => ordena(a),
        "ruta-vaciar" => {
            a.ruta.clear();
            rutas(a);
        }
        "csv" => {
            let t = a_csv(a.visibles.iter().map(|&i| a.e(i)));
            let _ = descarga("club-camara-antares.csv", "text/csv;charset=utf-8", &t);
        }
        "geojson" => {
            let t = a_geojson(a.visibles.iter().map(|&i| a.e(i)));
            let _ = descarga("club-camara-antares.geojson", "application/geo+json", &t);
        }
        "compartir" => {
            let u = ventana().location().href().unwrap_or_default();
            let p = ventana().navigator().clipboard().write_text(&u);
            wasm_bindgen_futures::spawn_local(async move {
                let r = wasm_bindgen_futures::JsFuture::from(p).await;
                con(|a| a.avisar(if r.is_ok() { "Enlace copiado." } else { "No se ha podido copiar: usa la barra de direcciones." }));
            });
        }
        _ => {}
    }
}

fn rutas(a: &mut App) {
    if a.panel == Panel::Ruta {
        interfaz::ruta(a);
    }
    interfaz::pestanas(a);
    a.filtrar();
}

fn ordena(a: &mut App) {
    let p: Vec<(f64, f64)> = a.yo.into_iter().chain(a.ruta.iter().map(|&i| (a.e(i).lat, a.e(i).lon))).collect();
    let k = usize::from(a.yo.is_some());
    a.ruta = ordenar(&p, k == 1).into_iter().filter(|&i| i >= k).map(|i| a.ruta[i - k]).collect();
    a.panel = Panel::Ruta;
    rutas(a);
    // Encuadra solo la ronda.
    let v = std::mem::replace(&mut a.visibles, a.ruta.clone());
    a.encuadrar();
    a.visibles = v;
}

/// Pide la posición. Si no se concede, vale el centro del mapa.
fn situar() {
    let fija = |x: f64, y: f64, s: &str| {
        con(|a| {
            a.yo = Some((x, y));
            a.filtrar();
            if a.panel == Panel::Ruta {
                interfaz::ruta(a);
            }
            a.avisar(s);
            let (x, y) = a_mundo(x, y);
            a.volar(Camara { x, y, dist: 1900.0, altura: 0.7, ..a.cam });
        });
    };
    let bien = Closure::once_into_js(move |p: web_sys::Position| {
        let c = p.coords();
        fija(c.latitude(), c.longitude(), "Estas son las empresas del Club que tienes más cerca.");
    });
    let mal = Closure::once_into_js(move || {
        if let Some((x, y)) = con(|a| a.centro()) {
            fija(x, y, "Sin acceso a tu ubicación: ordeno desde el centro del mapa.");
        }
    });
    let o = web_sys::PositionOptions::new();
    o.set_timeout(9000);
    // Esperar a salir del préstamo actual: algunos navegadores responden en el acto.
    if let Ok(g) = ventana().navigator().geolocation() {
        let _ = g.get_current_position_with_error_callback_and_options(bien.unchecked_ref(), Some(mal.unchecked_ref()), &o);
    }
}
