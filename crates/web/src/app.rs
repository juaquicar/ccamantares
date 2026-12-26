//! Estado de la aplicación y bucle de dibujo.
use crate::camara::{aplica, rampa, Camara, Vuelo, M4};
use crate::dom::*;
use crate::interfaz;
use crate::malla;
use crate::motor::{origen, Escena, Motor, PASO_TESELA};
use crate::tema::{Tema, FAMILIA};
use antares_nucleo::afinidad::Afinidad;
use antares_nucleo::binario::{Edificio, Tesela, LADO};
use antares_nucleo::buscador::Buscador;
use antares_nucleo::geo::{a_latlon, a_mundo, distancia};
use antares_nucleo::modelo::{familia, Directorio, Empresa};
use antares_nucleo::texto::normalizar;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::HtmlElement;

pub struct Grupo {
    pub x: f64,
    pub y: f64,
    pub miembros: Vec<usize>,
    pub alto: f64,
    pub activos: usize,
    pub color: u32,
    /// Posición y opacidad animadas: los haces se juntan y se separan al cambiar la escala.
    mx: f64,
    my: f64,
    alfa: f64,
    lider: usize,
    /// Empresas que representa si es líder.
    pub suma: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Panel {
    Empresas,
    Ruta,
    Club,
    Tiempo,
}

#[derive(Default, Clone, PartialEq)]
pub struct Filtro {
    pub q: String,
    pub nec: String,
    pub fam: Option<usize>,
    pub loc: String,
    pub cat: String,
    pub amb: String,
    pub oferta: bool,
    /// "", "adheridas" o "colaboradoras": los dos listados del Club.
    pub clase: String,
    pub hasta: Option<u16>,
    /// Punto de reunión del edificio elegido: solo las de ese grupo.
    pub grupo: Option<usize>,
}
impl Filtro {
    pub fn vacio(&self) -> bool {
        *self == Filtro::default()
    }
}

struct Rotulo {
    e: HtmlElement,
    texto: String,
    ancho: f64,
    alto: f64,
    visto: bool,
}

pub struct App {
    pub dir: Directorio,
    pub fam: Vec<usize>,
    pub grupos: Vec<Grupo>,
    pub buscador: Buscador,
    pub afin: Afinidad,
    pub motor: Motor,
    pub cam: Camara,
    pub vuelo: Option<Vuelo>,
    pub tema: Tema,
    pub f: Filtro,
    pub visibles: Vec<usize>,
    pub sel: Option<usize>,
    /// La ficha está desplegada; si no, es una tarjeta con lo esencial.
    pub larga: bool,
    pub encima: Option<usize>,
    pub ruta: Vec<usize>,
    pub yo: Option<(f64, f64)>,
    pub panel: Panel,
    pub hoja: u8,
    pub densidad: bool,
    pub red: bool,
    pub gira: bool,
    pub presenta: Option<f64>,
    pub reproduce: Option<f64>,
    pub portada: bool,
    pub movil: bool,
    pub calma: bool,
    pub anios: (u16, u16),
    // Entrada
    pub punteros: HashMap<i32, (f64, f64)>,
    pub pulsado: Option<(f64, f64, f64)>,
    pub movido: bool,
    pub rota: bool,
    pub inercia: (f64, f64),
    pub zoom: f64,
    pub zoom_en: (f64, f64),
    pub ultima: f64,
    // Dibujo
    escena: Escena,
    indice: Vec<(i32, i32, f32)>,
    pidiendo: HashSet<(i32, i32)>,
    fallidas: HashMap<(i32, i32), f64>,
    llegadas: Vec<((i32, i32), Vec<u8>)>,
    alturas: HashMap<usize, f64>,
    rotulos: Vec<Rotulo>,
    colmena_en: (f64, f64, f64),
    pub celdas: Vec<(f64, f64, f64, usize)>,
    cuadro: u64,
    t: f64,
    antes: f64,
    lento: f64,
    /// Resolución respecto a la de la pantalla, en movimiento y con la cámara parada.
    viva: f64,
    nitida: f64,
    movida: f64,
    parada: bool,
    fija: bool,
    aviso_hasta: f64,
    tapado: Vec<[f64; 4]>,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Acceso a la aplicación. Si ya está en uso (un evento dentro de otro), no hace nada.
pub fn con<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

pub fn ahora() -> f64 {
    ventana().performance().map_or(0.0, |p| p.now())
}

/// Sede del Club: Torre Sevilla.
pub const CLUB: (f64, f64) = (37.39131, -6.01029);

const LUGARES: [(&str, f64, f64); 11] = [
    ("Giralda", 37.386207, -5.992556), ("Torre Sevilla", 37.39131, -6.01029), ("Plaza de España", 37.376974, -5.98694),
    ("Setas", 37.393119, -5.991853), ("Santa Justa", 37.39133, -5.97518), ("Isla de la Cartuja", 37.4066, -6.0055),
    ("Triana", 37.3838, -6.0045), ("Nervión", 37.3841, -5.9706), ("Los Remedios", 37.3745, -5.9998),
    ("FIBES", 37.403475, -5.933106), ("Aeropuerto", 37.417703, -5.894929),
];

fn infla(b: &[u8]) -> Option<Tesela> {
    Tesela::leer(&miniz_oxide::inflate::decompress_to_vec(b).ok()?)
}

pub fn general(movil: bool) -> Camara {
    Camara { x: 500.0, y: 100.0, dist: if movil { 10_500.0 } else { 7800.0 }, rumbo: 0.2, altura: 0.82, dx: 0.0, dy: 0.0 }
}
pub fn espana() -> Camara {
    let (x, y) = a_mundo(39.4, -4.3);
    Camara { x, y, dist: 1_750_000.0, rumbo: 0.0, altura: 1.0, dx: 0.0, dy: 0.0 }
}

pub async fn arrancar() -> Result<(), String> {
    let canvas: web_sys::HtmlCanvasElement = el("mapa").and_then(|c| c.dyn_into().ok()).ok_or("falta el lienzo")?;
    let o = web_sys::WebGlContextAttributes::new();
    o.set_antialias(false);
    o.set_depth(false);
    o.set_alpha(false);
    o.set_power_preference(web_sys::WebGlPowerPreference::HighPerformance);
    let gl = canvas
        .get_context_with_context_options("webgl2", &o)
        .ok()
        .flatten()
        .and_then(|g| g.dyn_into().ok())
        .ok_or("Este navegador no tiene WebGL 2. Prueba con una versión reciente de Chrome, Firefox, Edge o Safari.")?;
    let tactil = consulta("(pointer: coarse)");
    let movil = consulta("(max-width: 820px)");
    let mut motor = Motor::nuevo(canvas, gl, tactil)?;
    let dpr = ventana().device_pixel_ratio();
    let (mut viva, mut nitida) = (if tactil { (1.6 / dpr).min(1.0) } else { 1.0 }, 1.0);
    let params = ventana().location().search().unwrap_or_default();
    let fija = params.contains("calidad=");
    if params.contains("calidad=baja") {
        (motor.sombras, motor.detalle) = (false, 0.4);
        (viva, nitida) = (0.8 / dpr, 0.8 / dpr);
    }

    let error = |e: JsValue| format!("No llegan los datos ({}).", e.as_string().unwrap_or_else(|| "sin conexión".into()));
    let (emp, ind, ibe, met) = (baja("datos/empresas.json"), baja("datos/indice.json"), baja("datos/iberia.bin"), baja("datos/metro.bin"));
    // Las cuatro peticiones salen a la vez.
    let (emp, ind, ibe, met) = junta4(emp, ind, ibe, met).await;
    let dir: Directorio = serde_json::from_slice(&emp.map_err(error)?).map_err(|e| e.to_string())?;
    let ind: Vec<(i32, i32, f32, u32)> = serde_json::from_slice(&ind.map_err(error)?).map_err(|e| e.to_string())?;
    if let Some(t) = ibe.ok().and_then(|b| infla(&b)) {
        let mut t = t;
        // Las costas y los límites, además de rellenos, son líneas.
        t.vias = t.suelo.iter().filter(|s| s.0 != 1).flat_map(|s| s.1.iter()).map(|a| {
            let mut a = a.clone();
            a.push(a[0]);
            (0, a)
        }).collect();
        motor.iberia = Some(motor.subir(&malla::construir(t), 0.0, 0.0, 50.0, 3e6, 0.0, 0.0)?);
    }
    if let Some(t) = met.ok().and_then(|b| infla(&b)) {
        motor.metro = Some(motor.subir(&malla::construir(t), 0.0, 0.0, 1.0, 5e4, 0.0, 0.0)?);
    }

    let fam: Vec<usize> = dir.empresas.iter().map(|e| familia(&e.sector)).collect();
    let n = dir.empresas.iter().map(|e| e.grupo as usize + 1).max().unwrap_or(0);
    let mut grupos: Vec<Grupo> = (0..n).map(|i| Grupo { x: 0.0, y: 0.0, miembros: vec![], alto: 12.0, activos: 0, color: 0, mx: 0.0, my: 0.0, alfa: 0.0, lider: i, suma: 0 }).collect();
    for (i, e) in dir.empresas.iter().enumerate() {
        let g = &mut grupos[e.grupo as usize];
        if g.miembros.is_empty() {
            (g.x, g.y) = a_mundo(e.lat, e.lon);
            (g.mx, g.my) = (g.x, g.y);
        }
        g.miembros.push(i);
    }
    let anios = dir.empresas.iter().filter_map(|e| e.anio_alta()).fold((9999, 0), |a: (u16, u16), d| (a.0.min(d), a.1.max(d)));
    let calma = consulta("(prefers-reduced-motion: reduce)");
    let t = ahora();
    let mut a = App {
        fam, grupos, buscador: Buscador::nuevo(&dir.empresas), afin: Afinidad::nueva(&dir.empresas), motor,
        cam: espana(), vuelo: None, tema: lee("tema").map_or(Tema::Noche, |s| Tema::de(&s)), f: Filtro::default(), visibles: vec![],
        sel: None, larga: false, encima: None, ruta: vec![], yo: None, panel: Panel::Empresas, hoja: 0, densidad: false, red: true, gira: false,
        presenta: None, reproduce: None, portada: true, movil, calma, anios, punteros: HashMap::new(), pulsado: None, movido: false,
        rota: false, inercia: (0.0, 0.0), zoom: 0.0, zoom_en: (0.0, 0.0), ultima: t,
        escena: Escena { grupos: vec![0; 2048], ..Default::default() }, indice: ind.iter().map(|i| (i.0, i.1, i.2)).collect(),
        pidiendo: HashSet::new(), fallidas: HashMap::new(), llegadas: vec![], alturas: HashMap::new(), rotulos: vec![],
        colmena_en: (0.0, 0.0, 0.0), celdas: vec![], cuadro: 0, t: 0.0, antes: t, lento: 0.0, viva, nitida, movida: 0.0, parada: false, fija, aviso_hasta: 0.0, tapado: vec![], dir,
    };
    interfaz::montar(&mut a);
    a.leer_enlace();
    a.filtrar();
    a.aplicar_tema();
    APP.with(|x| *x.borrow_mut() = Some(a));
    crate::entrada::escuchar();
    bucle();
    Ok(())
}

async fn junta4<T>(a: impl std::future::Future<Output = T>, b: impl std::future::Future<Output = T>, c: impl std::future::Future<Output = T>, d: impl std::future::Future<Output = T>) -> (T, T, T, T) {
    use std::task::Poll;
    let (mut a, mut b, mut c, mut d) = (Box::pin(a), Box::pin(b), Box::pin(c), Box::pin(d));
    let mut r = (None, None, None, None);
    std::future::poll_fn(move |cx| {
        macro_rules! va {
            ($f:ident, $r:expr) => {
                if $r.is_none() {
                    if let Poll::Ready(v) = $f.as_mut().poll(cx) {
                        $r = Some(v);
                    }
                }
            };
        }
        va!(a, r.0);
        va!(b, r.1);
        va!(c, r.2);
        va!(d, r.3);
        if r.0.is_some() && r.1.is_some() && r.2.is_some() && r.3.is_some() {
            Poll::Ready((r.0.take().unwrap(), r.1.take().unwrap(), r.2.take().unwrap(), r.3.take().unwrap()))
        } else {
            Poll::Pending
        }
    })
    .await
}

fn bucle() {
    type C = Closure<dyn FnMut(f64)>;
    let f: std::rc::Rc<RefCell<Option<C>>> = Default::default();
    let g = f.clone();
    let pide = |c: &C| {
        let _ = ventana().request_animation_frame(c.as_ref().unchecked_ref());
    };
    *g.borrow_mut() = Some(Closure::new(move |t: f64| {
        let r = con(|a| a.cuadro(t)).unwrap_or(Ok(()));
        match r {
            Ok(()) => pide(f.borrow().as_ref().unwrap()),
            Err(e) => {
                con(|a| a.avisar(&format!("El mapa se ha parado: {e}. Recarga la página.")));
            }
        }
    }));
    pide(g.borrow().as_ref().unwrap());
}

fn componentes(c: u32) -> [f32; 3] {
    [16, 8, 0].map(|d| ((c >> d) & 255) as f32 / 255.0)
}
const ROJO: u32 = 0xff2a3f;

impl App {
    pub fn e(&self, i: usize) -> &Empresa {
        &self.dir.empresas[i]
    }
    pub fn tamano(&self) -> (f64, f64) {
        (self.motor.canvas.client_width().max(1) as f64, self.motor.canvas.client_height().max(1) as f64)
    }
    pub fn aspecto(&self) -> f64 {
        let (w, h) = self.tamano();
        w / h
    }

    // ───────── Filtros ─────────
    /// ¿Pasa los filtros? `salvo` deja fuera uno, para contar cuántas habría en cada opción.
    pub fn pasa(&self, i: usize, salvo: &str) -> bool {
        let (e, f) = (self.e(i), &self.f);
        (salvo == "nec" || f.nec.is_empty() || e.necesidades.contains(&f.nec))
            && (salvo == "fam" || f.fam.is_none_or(|x| self.fam[i] == x))
            && (salvo == "loc" || f.loc.is_empty() || e.localidad == f.loc)
            && (salvo == "cat" || f.cat.is_empty() || e.categorias.contains(&f.cat))
            && (salvo == "amb" || f.amb.is_empty() || e.ambito.contains(&f.amb))
            && (salvo == "clase" || match f.clase.as_str() { "adheridas" => e.adherida, "colaboradoras" => e.colaboradora, _ => true })
            && (!f.oferta || e.oferta.is_some())
            && (salvo == "grupo" || f.grupo.is_none_or(|g| e.grupo as usize == g))
            && (salvo == "hasta" || f.hasta.is_none_or(|h| e.anio_alta().is_some_and(|d| d <= h)))
    }

    pub fn encontradas(&self) -> Vec<usize> {
        if self.f.q.trim().is_empty() { (0..self.dir.empresas.len()).collect() } else { self.buscador.buscar(&self.f.q).into_iter().map(|x| x.0).collect() }
    }

    pub fn filtrar(&mut self) {
        // Elegir un edificio acorta la lista, pero en el mapa siguen las demás.
        let en_mapa: Vec<usize> = self.encontradas().into_iter().filter(|&i| self.pasa(i, "grupo")).collect();
        let mut v: Vec<usize> = en_mapa.iter().copied().filter(|&i| self.pasa(i, "")).collect();
        if let Some((a, o)) = self.yo {
            if self.f.q.trim().is_empty() {
                v.sort_by(|&x, &y| distancia(a, o, self.e(x).lat, self.e(x).lon).total_cmp(&distancia(a, o, self.e(y).lat, self.e(y).lon)));
            }
        }
        self.grupos.iter_mut().for_each(|g| g.activos = 0);
        let mut cuenta = vec![[0u16; 9]; self.grupos.len()];
        for &i in &en_mapa {
            let g = self.dir.empresas[i].grupo as usize;
            self.grupos[g].activos += 1;
            cuenta[g][self.fam[i]] += 1;
        }
        for (g, c) in self.grupos.iter_mut().zip(&cuenta) {
            let k = (0..9).max_by_key(|&k| (c[k], 9 - k)).unwrap_or(0);
            g.color = FAMILIA[k];
        }
        self.visibles = v;
        self.colmena_en.2 = 0.0;
        interfaz::lista(self);
        interfaz::tiempo(self);
        self.escribir_enlace();
    }

    /// Encuadra lo filtrado: si casi todo está en un sitio, los rezagados no mandan.
    pub fn encuadrar(&mut self) {
        let v: Vec<(f64, f64)> = self.visibles.iter().map(|&i| { let g = &self.grupos[self.e(i).grupo as usize]; (g.x, g.y) }).collect();
        if v.is_empty() {
            return;
        }
        let med = |k: fn(&(f64, f64)) -> f64| {
            let mut x: Vec<f64> = v.iter().map(k).collect();
            x.sort_by(f64::total_cmp);
            (x[x.len() / 10], x[x.len() / 2], x[x.len() - 1 - x.len() / 10])
        };
        let (x, y) = (med(|p| p.0), med(|p| p.1));
        let r = (x.2 - x.0).max(y.2 - y.0);
        let (cx, cy) = if r < 60_000.0 { ((x.0 + x.2) / 2.0, (y.0 + y.2) / 2.0) } else { (x.1, y.1) };
        let r = if r < 60_000.0 { r } else { 16_000.0 };
        let d = (r * if self.movil { 2.2 } else { 1.35 }).clamp(900.0, 90_000.0);
        self.volar(Camara { x: cx, y: cy, dist: d, altura: if d > 20_000.0 { 0.8 } else { 0.6 }, ..self.cam });
    }

    // ───────── Cámara ─────────
    pub fn volar(&mut self, b: Camara) {
        let mut b = b;
        b.acota();
        self.inercia = (0.0, 0.0);
        self.zoom = 0.0;
        self.vuelo = Some(Vuelo::nuevo(self.cam, b, ahora(), if self.calma { 0.02 } else { 1.0 }));
    }
    pub fn tocar(&mut self) {
        self.ultima = ahora();
        self.gira = false;
        if self.presenta.take().is_some() {
            interfaz::herramientas(self);
        }
        self.vuelo = None;
    }
    pub fn entrar(&mut self) {
        if !self.portada {
            return;
        }
        self.portada = false;
        clase("portada", "fuera", true);
        clase("raiz", "dentro", true);
        if self.sel.is_none() && self.f.vacio() {
            self.volar(general(self.movil));
            self.gira = !self.calma;
        }
    }
    pub fn ir_a_punto(&mut self, x: f64, y: f64, alto: f64) {
        // Lo bastante lejos para ver también a las vecinas: cuantas más haya cerca, más se baja.
        let mut cerca: Vec<f64> = self.grupos.iter().filter(|g| g.activos > 0).map(|g| (g.x - x).hypot(g.y - y)).collect();
        cerca.sort_by(f64::total_cmp);
        let d = (cerca.get(6).copied().unwrap_or(0.0) * 3.2).clamp(750.0, 1900.0).max(380.0 + alto * 3.2) * if self.movil { 1.7 } else { 1.0 };
        self.volar(Camara { x, y, dist: d, rumbo: self.cam.rumbo + 0.5, altura: 0.66, ..self.cam });
        self.gira = !self.calma;
    }
    pub fn elegir(&mut self, i: usize, vuela: bool) {
        if self.sel != Some(i) {
            self.larga = false;
        }
        self.sel = Some(i);
        self.portada = false;
        clase("portada", "fuera", true);
        clase("raiz", "dentro", true);
        let g = &self.grupos[self.e(i).grupo as usize];
        let (x, y, h) = (g.x, g.y, g.alto);
        if vuela {
            self.ir_a_punto(x, y, h);
        }
        interfaz::ficha(self);
        self.escribir_enlace();
    }
    pub fn soltar(&mut self) {
        self.sel = None;
        self.larga = false;
        self.gira = false;
        interfaz::ficha(self);
        self.escribir_enlace();
    }

    // ───────── Enlace compartible ─────────
    fn escribir_enlace(&self) {
        if self.reproduce.is_some() || self.presenta.is_some() {
            return;
        }
        let mut p: Vec<String> = Vec::new();
        let mut mete = |k: &str, v: &str| {
            if !v.is_empty() {
                p.push(format!("{k}={}", String::from(js_sys::encode_uri_component(v))));
            }
        };
        mete("empresa", self.sel.map_or("", |i| &self.dir.empresas[i].slug));
        mete("listado", &self.f.clase);
        mete("busca", self.f.q.trim());
        mete("necesito", &self.f.nec);
        mete("localidad", &self.f.loc);
        mete("categoria", &self.f.cat);
        mete("familia", &self.f.fam.map(|f| f.to_string()).unwrap_or_default());
        mete("ruta", &self.ruta.iter().map(|&i| self.e(i).slug.as_str()).collect::<Vec<_>>().join("~"));
        let u = if p.is_empty() { ventana().location().pathname().unwrap_or_default() + &ventana().location().search().unwrap_or_default() } else { format!("#{}", p.join("&")) };
        if let Ok(h) = ventana().history() {
            let _ = h.replace_state_with_url(&JsValue::NULL, "", Some(&u));
        }
    }
    fn leer_enlace(&mut self) {
        let h = ventana().location().hash().unwrap_or_default();
        let por_slug = |d: &Directorio, s: &str| d.empresas.iter().position(|e| e.slug == s);
        let mut sel = None;
        for (k, v) in h.trim_start_matches('#').split('&').filter_map(|p| p.split_once('=')) {
            let v = js_sys::decode_uri_component(v).ok().and_then(|s| s.as_string()).unwrap_or_default();
            match k {
                "empresa" => sel = por_slug(&self.dir, &v),
                "busca" => {
                    if let Some(i) = el("busca").and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                        i.set_value(&v);
                    }
                    self.f.q = v;
                }
                "listado" if v == "adheridas" || v == "colaboradoras" => self.f.clase = v,
                "necesito" => self.f.nec = v,
                "localidad" => self.f.loc = v,
                "categoria" => self.f.cat = v,
                "familia" => self.f.fam = v.parse().ok().filter(|f| *f < 9),
                "ruta" => self.ruta = v.split('~').filter_map(|s| por_slug(&self.dir, s)).take(10).collect(),
                _ => {}
            }
        }
        if let Some(i) = sel {
            self.elegir(i, true);
        } else if !self.f.vacio() || !self.ruta.is_empty() {
            self.portada = false;
            clase("portada", "fuera", true);
            clase("raiz", "dentro", true);
            self.filtrar();
            self.encuadrar();
            if !self.ruta.is_empty() {
                interfaz::abrir(self, Panel::Ruta);
            }
        }
    }

    pub fn avisar(&mut self, s: &str) {
        pon("aviso", &esc(s));
        clase("aviso", "ver", true);
        self.aviso_hasta = ahora() + 4200.0;
    }
    pub fn aplicar_tema(&mut self) {
        if let Some(r) = doc().document_element() {
            let _ = r.set_attribute("data-tema", self.tema.nombre());
        }
        guarda("tema", self.tema.nombre());
        interfaz::herramientas(self);
    }

    // ───────── Un cuadro ─────────
    fn cuadro(&mut self, t: f64) -> Result<(), String> {
        let ahora = ahora();
        self.cuadro += 1;
        let dt = (t - self.antes).clamp(0.0, 100.0);
        let quieto = self.vuelo.is_none() && self.punteros.is_empty() && self.zoom.abs() < 1e-4 && self.inercia == (0.0, 0.0);
        // Sin tocar nada, la mitad de cuadros: la batería lo agradece.
        if quieto && ahora - self.ultima > 6000.0 && self.cuadro % 2 == 1 && self.reproduce.is_none() {
            return Ok(());
        }
        self.antes = t;
        if !self.calma {
            self.t += dt;
        }
        self.adaptar(dt, ahora);
        self.mover(dt, ahora);
        self.relojes(ahora);
        self.cargar(ahora)?;
        let vp = self.cam.matriz(self.aspecto());
        self.componer(&vp, dt);
        self.rotular(&vp);
        self.motor.pintar(&self.cam, self.tema, self.t, ahora, &self.escena)?;
        if self.cuadro == 2 {
            clase("raiz", "listo", true);
        }
        Ok(())
    }

    /// Con la cámara parada, un píxel del lienzo es un píxel de la pantalla. En pleno movimiento se
    /// aligera si el equipo no llega: primero detalle lejano y sombras, y la resolución al final.
    fn adaptar(&mut self, dt: f64, ahora: f64) {
        let dpr = ventana().device_pixel_ratio();
        let mueve = self.vuelo.is_some() || !self.punteros.is_empty() || self.zoom.abs() > 1e-3 || self.inercia != (0.0, 0.0);
        if mueve {
            self.movida = ahora;
        }
        let para = ahora - self.movida > 200.0;
        if para != self.parada {
            self.parada = para;
            self.lento = 16.0;
        }
        self.motor.escala = dpr * if para { self.nitida } else { self.viva };
        if self.fija || self.cuadro < 60 || !self.llegadas.is_empty() || !self.pidiendo.is_empty() || dt >= 100.0 || dt <= 0.0 {
            return;
        }
        self.lento = self.lento * 0.96 + dt * 0.04;
        if self.cuadro.is_multiple_of(50) && self.lento > if para { 45.0 } else { 30.0 } && ahora - self.ultima < 6000.0 {
            if self.motor.sombras {
                self.motor.sombras = false;
            } else if self.motor.detalle > 0.5 {
                self.motor.detalle *= 0.7;
            } else if para {
                // Parada nunca baja de la resolución CSS.
                self.nitida = (self.nitida * 0.85).max((1.0 / dpr).min(1.0));
            } else {
                self.viva = (self.viva * 0.8).max(0.6 / dpr.max(1.0));
            }
            self.lento = 16.0;
        }
    }

    fn mover(&mut self, dt: f64, ahora: f64) {
        // Centro de la parte libre de la pantalla.
        let (w, h) = self.tamano();
        let caja = |id: &str, k: &str| el(id).filter(|e| e.class_list().contains(k)).map(|e| e.get_bounding_client_rect());
        if self.cuadro % 10 == 1 {
            self.movil = consulta("(max-width: 820px)");
        }
        let (mut dx, mut dy) = (0.0, 0.0);
        if self.portada {
            dx = if self.movil { 0.0 } else { 0.28 };
            dy = if self.movil { 0.30 } else { 0.0 };
        } else if self.movil {
            let sube = caja("ficha", "ver").or_else(|| caja("panel", "ver")).map_or(0.0, |r| (h - r.top()).clamp(0.0, h * 0.62));
            dy = sube / h;
        } else {
            dx = (caja("panel", "ver").map_or(0.0, |r| r.right()) - caja("ficha", "ver").map_or(0.0, |r| w - r.left())) / w;
        }
        let k = 1.0 - (-dt / 160.0).exp();
        // Un edificio alto necesita cielo: su base baja en la pantalla.
        if let Some(i) = self.sel {
            dy -= (self.grupos[self.e(i).grupo as usize].alto / 420.0).min(0.34) * if self.movil { 0.4 } else { 1.0 };
        }
        self.cam.dx += (dx - self.cam.dx) * k;
        self.cam.dy += (dy - self.cam.dy) * k;

        if let Some(v) = self.vuelo {
            let (c, fin) = v.en(ahora);
            self.cam = Camara { dx: self.cam.dx, dy: self.cam.dy, ..c };
            if fin {
                self.vuelo = None;
                self.ultima = ahora;
            }
            return;
        }
        if self.zoom.abs() > 1e-4 {
            let p = self.zoom * (1.0 - (-dt / 70.0).exp());
            self.zoom -= p;
            self.acercar(p.exp(), self.zoom_en);
        }
        if self.inercia != (0.0, 0.0) && self.punteros.is_empty() {
            self.cam.x += self.inercia.0 * dt;
            self.cam.y += self.inercia.1 * dt;
            let f = (-dt / 110.0).exp();
            self.inercia = (self.inercia.0 * f, self.inercia.1 * f);
            if self.inercia.0.hypot(self.inercia.1) < self.cam.dist * 2e-6 {
                self.inercia = (0.0, 0.0);
            }
        }
        if self.gira && self.punteros.is_empty() {
            self.cam.rumbo += dt * if self.sel.is_some() { 5.5e-5 } else { 2.2e-5 };
        }
        self.cam.acota();
    }

    /// Escala la distancia dejando fijo el punto del suelo bajo el cursor.
    pub fn acercar(&mut self, f: f64, en: (f64, f64)) {
        let d0 = self.cam.dist;
        let p = self.cam.suelo(en.0, en.1, self.aspecto());
        self.cam.dist *= f;
        self.cam.acota();
        let f = self.cam.dist / d0;
        if let Some((x, y)) = p {
            if x.hypot(y) < d0 * 4.0 {
                self.cam.x += x * (1.0 - f);
                self.cam.y += y * (1.0 - f);
            }
        }
    }

    fn relojes(&mut self, ahora: f64) {
        if self.aviso_hasta > 0.0 && ahora > self.aviso_hasta {
            self.aviso_hasta = 0.0;
            clase("aviso", "ver", false);
        }
        if let Some(s) = self.reproduce.filter(|s| ahora > *s) {
            let a = self.f.hasta.unwrap_or(self.anios.0) + 1;
            if a > self.anios.1 {
                self.reproduce = None;
                self.f.hasta = None;
            } else {
                self.f.hasta = Some(a);
                self.reproduce = Some(s.max(ahora - 100.0) + 1100.0);
            }
            self.filtrar();
        }
        if self.presenta.is_some_and(|s| ahora > s) && !self.visibles.is_empty() {
            // Salto pseudoaleatorio: recorre sin repetir vecinos.
            let i = self.visibles[(ahora as usize / 7919 * 101 + self.cuadro as usize) % self.visibles.len()];
            self.elegir(i, true);
            self.presenta = Some(ahora + 11_000.0);
        }
    }

    // ───────── Ciudad ─────────
    fn cargar(&mut self, ahora: f64) -> Result<(), String> {
        if let Some((k, b)) = self.llegadas.pop() {
            if let Some(t) = infla(&b) {
                let m = malla::construir(t);
                for &(g, h) in &m.alturas {
                    let h = h as f64 * PASO_TESELA;
                    let v = self.alturas.entry(g as usize).or_insert(0.0);
                    *v = v.max(h);
                    if let Some(x) = self.grupos.get_mut(g as usize) {
                        x.alto = *v;
                    }
                }
                let alto = self.indice.iter().find(|i| (i.0, i.1) == k).map_or(200.0, |i| i.2);
                let (x, y) = origen(k);
                let b = self.motor.subir(&m, x, y, PASO_TESELA, LADO, alto, if self.calma { -1e5 } else { ahora })?;
                self.motor.bloques.insert(k, b);
                // Al llegar su edificio se sabe la altura: se vuelve a encuadrar.
                if let Some(g) = self.sel.map(|i| self.e(i).grupo as usize).filter(|g| m.alturas.iter().any(|x| x.0 as usize == *g)) {
                    let (x, y, h) = (self.grupos[g].x, self.grupos[g].y, self.grupos[g].alto);
                    if h > 30.0 && self.punteros.is_empty() && (self.cam.x - x).hypot(self.cam.y - y) < 50_000.0 {
                        self.cam.rumbo -= 0.5;
                        self.ir_a_punto(x, y, h);
                    }
                }
            }
        }
        if !self.cuadro.is_multiple_of(6) || (self.cam.dist > 70_000.0 && !self.portada) {
            return Ok(());
        }
        // Durante la portada ya se va bajando el centro de Sevilla.
        let c = match self.vuelo {
            _ if self.portada => general(self.movil),
            Some(v) => v.en(v.t0 + v.dura).0,
            None => self.cam,
        };
        let tope = if self.movil { 8500.0 } else { 17_000.0 };
        let r = (c.dist * 1.7 + 1600.0).min(tope);
        let d = |i: &(i32, i32)| ((i.0 as f64 + 0.5) * LADO - c.x).hypot((i.1 as f64 + 0.5) * LADO - c.y);
        let sobran: Vec<_> = self.motor.bloques.keys().copied().filter(|k| d(k) > (r * 2.0).max(9000.0)).collect();
        for k in sobran {
            if let Some(b) = self.motor.bloques.remove(&k) {
                self.motor.soltar(b);
            }
        }
        let mut faltan: Vec<(i32, i32)> = self.indice.iter().map(|i| (i.0, i.1)).filter(|k| {
            d(k) < r && !self.motor.bloques.contains_key(k) && !self.pidiendo.contains(k) && self.fallidas.get(k).is_none_or(|t| ahora - t > 8000.0)
        }).collect();
        faltan.sort_by(|a, b| d(a).total_cmp(&d(b)));
        for k in faltan.into_iter().take(8usize.saturating_sub(self.pidiendo.len())) {
            self.pidiendo.insert(k);
            wasm_bindgen_futures::spawn_local(async move {
                let r = baja(&format!("datos/t/{}_{}.bin", k.0, k.1)).await;
                con(|a| {
                    a.pidiendo.remove(&k);
                    match r {
                        Ok(b) => a.llegadas.push((k, b)),
                        Err(_) => {
                            a.fallidas.insert(k, self::ahora());
                        }
                    }
                });
            });
        }
        Ok(())
    }

    pub fn proyecta(&self, vp: &M4, x: f64, y: f64, z: f64) -> Option<(f64, f64, f64)> {
        let p = aplica(vp, [(x - self.cam.x) as f32, (y - self.cam.y) as f32, z as f32]);
        if p[3] <= 0.0 {
            return None;
        }
        let (w, h) = self.tamano();
        let (nx, ny) = ((p[0] / p[3]) as f64, (p[1] / p[3]) as f64);
        Some(((nx * 0.5 + 0.5) * w, (0.5 - ny * 0.5) * h, p[3] as f64))
    }
    /// Metros que mide un píxel CSS a esa distancia de la cámara.
    fn px(&self, prof: f64) -> f64 {
        prof * 2.0 * (crate::camara::FOV / 2.0).tan() / self.tamano().1
    }
    /// Altura de la esfera sobre el suelo.
    pub fn cota(&self, g: usize, prof: f64) -> f64 {
        let s = &self.grupos[g];
        let f = self.cam.fino();
        let n = 44.0 + 9.0 * (s.suma.max(1) as f64).sqrt().min(9.0);
        s.alto + self.px(prof) * (n + (18.0 - n) * f)
    }
    /// Radio de la esfera en píxeles. De cerca, lo justo para que el número quepa dentro.
    fn radio(&self, suma: usize) -> f64 {
        let n = (suma.max(1) as f64).sqrt();
        let (lejos, cerca) = (4.2 + 2.6 * n.min(7.0), if suma > 1 { 7.0 + 0.8 * n.min(6.0) } else { 5.0 });
        lejos + (cerca - lejos) * self.cam.fino()
    }

    fn agrupar(&mut self, vp: &M4) {
        // A escala de ciudad cada edificio lleva su propia aguja: solo se juntan las que se pisarían.
        let (cerca, lejos) = if self.movil { (16.0, 44.0) } else { (14.0, 38.0) };
        let r = cerca + (lejos - cerca) * rampa(self.cam.dist, 15_000.0, 70_000.0);
        let sel = self.sel.map(|i| self.e(i).grupo as usize);
        let mut orden: Vec<usize> = (0..self.grupos.len()).filter(|&g| self.grupos[g].activos > 0).collect();
        orden.sort_by_key(|&g| (Some(g) != sel, std::cmp::Reverse(self.grupos[g].miembros.len()), g));
        let mut lideres: Vec<(usize, f64, f64)> = Vec::new();
        for g in &mut self.grupos {
            g.suma = 0;
        }
        for g in orden {
            let (x, y, n) = (self.grupos[g].x, self.grupos[g].y, self.grupos[g].activos);
            let p = self.proyecta(vp, x, y, 0.0);
            let l = match p {
                Some((a, b, _)) => lideres.iter().find(|l| Some(l.0) != sel && (l.1 - a).hypot(l.2 - b) < r).map(|l| l.0),
                None => None,
            };
            let l = l.unwrap_or_else(|| {
                if let Some((a, b, _)) = p {
                    lideres.push((g, a, b));
                }
                g
            });
            self.grupos[g].lider = l;
            self.grupos[l].suma += n;
        }
    }

    pub fn miembros_de(&self, lider: usize) -> Vec<usize> {
        (0..self.grupos.len()).filter(|&g| self.grupos[g].activos > 0 && self.grupos[g].lider == lider).collect()
    }

    fn componer(&mut self, vp: &M4, dt: f64) {
        if self.cuadro.is_multiple_of(4) {
            self.agrupar(vp);
        }
        let k = 1.0 - (-dt / 110.0).exp();
        let sel = self.sel.map(|i| self.e(i).grupo as usize);
        let mut hs: Vec<(f64, [f32; 10])> = Vec::with_capacity(400);
        let mut ondas = Vec::new();
        let mut arcos = Vec::new();
        let mut tex = std::mem::take(&mut self.escena.grupos);
        let empuje = self.f.hasta;
        let ruta: Vec<usize> = self.ruta.iter().map(|&i| self.e(i).grupo as usize).collect();
        let lejos = ((self.cam.dist - 40_000.0) / 60_000.0).clamp(0.0, 1.0);
        let club = a_mundo(CLUB.0, CLUB.1);
        for i in 0..self.grupos.len() {
            let l = self.grupos[i].lider;
            let (lx, ly) = (self.grupos[l].x, self.grupos[l].y);
            let g = &mut self.grupos[i];
            let vivo = g.activos > 0;
            let meta = if vivo && l == i && !self.densidad { 1.0 } else { 0.0 };
            if vivo {
                g.mx += (lx - g.mx) * k;
                g.my += (ly - g.my) * k;
            }
            g.alfa += (meta - g.alfa) * k;
            let elegido = sel == Some(i);
            let c = componentes(if elegido { ROJO } else { g.color });
            let on = if elegido { 1.0 } else if vivo { 0.55 } else { 0.0 };
            let j = (i + 1) * 4;
            if j + 3 < tex.len() {
                for q in 0..3 {
                    tex[j + q] = (c[q] * 255.0) as u8;
                }
                let v = tex[j + 3] as f64 / 255.0;
                tex[j + 3] = ((v + (on - v) * k.max(0.08)) * 255.0).round() as u8;
            }
            if g.alfa < 0.01 {
                continue;
            }
            let (x, y, alfa) = (g.mx, g.my, g.alfa);
            let Some((_, _, prof)) = self.proyecta(vp, x, y, 0.0) else { continue };
            let cota = self.cota(i, prof);
            let encima = self.encima == Some(i) || elegido;
            let grueso = self.radio(self.grupos[i].suma) * if encima { 1.35 } else { 1.0 };
            hs.push((prof, [(x - self.cam.x) as f32, (y - self.cam.y) as f32, 0.0, cota as f32, c[0], c[1], c[2], alfa as f32, grueso as f32, i as f32 * 0.37]));
            let px = self.px(prof);
            if elegido {
                ondas.extend([(x - self.cam.x) as f32, (y - self.cam.y) as f32, 0.0, (px * 120.0).max(40.0) as f32, c[0], c[1], c[2], alfa as f32, 0.0, 0.0]);
            }
            if let Some(h) = empuje {
                if self.grupos[i].miembros.iter().any(|&m| self.e(m).anio_alta() == Some(h)) {
                    ondas.extend([(x - self.cam.x) as f32, (y - self.cam.y) as f32, 0.0, (px * 90.0) as f32, 1.0, 0.85, 0.5, alfa as f32, 0.0, 0.0]);
                }
            }
            // La red: del Club a cada sede. De lejos siempre; de cerca, si se pide.
            let fuerza = if self.red { lejos.max(0.0) } else { 1.0 };
            let d = (x - club.0).hypot(y - club.1);
            if fuerza > 0.02 && !self.densidad && d > self.cam.dist * 0.03 && sel.is_none() {
                arcos.extend([(club.0 - self.cam.x) as f32, (club.1 - self.cam.y) as f32, (x - self.cam.x) as f32, (y - self.cam.y) as f32,
                    c[0], c[1], c[2], (alfa * fuerza * 0.75) as f32, (d * 0.17) as f32, (i as f32 * 0.618).fract()]);
            }
        }
        // El Club, en rojo, siempre presente.
        if let Some((_, _, prof)) = self.proyecta(vp, club.0, club.1, 0.0).filter(|_| !self.densidad) {
            let c = componentes(ROJO);
            let f = self.cam.fino();
            hs.push((prof, [(club.0 - self.cam.x) as f32, (club.1 - self.cam.y) as f32, 0.0, (180.0 + self.px(prof) * (74.0 - 34.0 * f)) as f32, c[0], c[1], c[2], 0.95, (7.5 - 1.5 * f) as f32, 0.0]));
        }
        // De lejos a cerca: la bola de delante tapa a la de detrás.
        hs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let haces = hs.into_iter().flat_map(|h| h.1).collect();
        for w in ruta.windows(2) {
            let (a, b) = (&self.grupos[w[0]], &self.grupos[w[1]]);
            let d = (a.x - b.x).hypot(a.y - b.y);
            arcos.extend([(a.x - self.cam.x) as f32, (a.y - self.cam.y) as f32, (b.x - self.cam.x) as f32, (b.y - self.cam.y) as f32, 1.0, 0.95, 0.85, 1.0, (d * 0.10 + 40.0) as f32, 0.0]);
        }
        if let Some((a, o)) = self.yo {
            let (x, y) = a_mundo(a, o);
            if let Some((_, _, prof)) = self.proyecta(vp, x, y, 0.0) {
                ondas.extend([(x - self.cam.x) as f32, (y - self.cam.y) as f32, 0.0, (self.px(prof) * 60.0) as f32, 0.45, 0.8, 1.0, 1.0, 0.0, 0.0]);
            }
        }
        // Rampa de la colmena: azul → rojo → ámbar → blanco.
        for n in 0..=100usize {
            let v = (n as f32 / 100.0).clamp(0.0, 1.0);
            let paradas = [[0.24, 0.36, 0.95], [0.85, 0.16, 0.42], [1.0, 0.62, 0.2], [1.0, 0.95, 0.75]];
            let s = v * 3.0;
            let (i, f) = ((s as usize).min(2), s - (s as usize).min(2) as f32);
            for q in 0..3 {
                tex[(400 + n) * 4 + q] = ((paradas[i][q] * (1.0 - f) + paradas[i + 1][q] * f) * 255.0) as u8;
            }
            tex[(400 + n) * 4 + 3] = 80;
        }
        self.escena = Escena { haces, ondas, arcos, apagado: if self.densidad { 1.0 } else if sel.is_some() { 0.75 } else { (0.75 * self.cam.fino() * rampa(self.cam.dist, 900.0, 3200.0)) as f32 }, grupos: tex };
        self.colmena();
    }

    /// Mapa de densidad: hexágonos cuyo tamaño acompaña a la escala.
    fn colmena(&mut self) {
        if !self.densidad {
            if let Some(b) = self.motor.colmena.take() {
                self.motor.soltar(b);
                self.celdas.clear();
            }
            return;
        }
        let lado = 2f64.powf((self.cam.dist * 0.045).log2().round()).clamp(180.0, 65_536.0);
        if self.colmena_en.2 == lado && (self.cam.x - self.colmena_en.0).hypot(self.cam.y - self.colmena_en.1) < lado * 60.0 {
            return;
        }
        let mismo = self.motor.colmena.as_ref().filter(|_| self.colmena_en.2 == lado).map(|b| b.nacida);
        let (ox, oy) = ((self.cam.x / lado).round() * lado, (self.cam.y / lado).round() * lado);
        self.colmena_en = (ox, oy, lado);
        let (q3, mut m) = (3f64.sqrt(), HashMap::<(i32, i32), usize>::new());
        for g in self.grupos.iter().filter(|g| g.activos > 0) {
            // Coordenadas axiales y redondeo cúbico.
            let (q, r) = ((q3 / 3.0 * g.x - g.y / 3.0) / lado, 2.0 / 3.0 * g.y / lado);
            let (mut a, b, mut c) = (q.round(), (-q - r).round(), r.round());
            let (da, db, dc) = ((a - q).abs(), (b + q + r).abs(), (c - r).abs());
            if da > db && da > dc {
                a = -b - c;
            } else if dc > db {
                c = -a - b;
            }
            *m.entry((a as i32, c as i32)).or_default() += g.activos;
        }
        let paso = lado / 100.0;
        let max = m.values().copied().max().unwrap_or(1) as f64;
        let mut t = Tesela::default();
        self.celdas.clear();
        for (&(q, r), &n) in &m {
            let (x, y) = (lado * q3 * (q as f64 + r as f64 / 2.0), lado * 1.5 * r as f64);
            let h = lado * (0.12 + 2.6 * (n as f64 / max).powf(0.6));
            let v = ((n as f64 / max).sqrt() * 98.0) as u32;
            self.celdas.push((x, y, h, n));
            if (x - ox).abs().max((y - oy).abs()) / paso > 32_000.0 {
                continue;
            }
            let a = (0..6).map(|i| {
                let (s, c) = (std::f64::consts::FRAC_PI_3 * i as f64 + std::f64::consts::FRAC_PI_6).sin_cos();
                (((x - ox + c * lado * 0.92) / paso) as i32, ((y - oy + s * lado * 0.92) / paso) as i32)
            }).collect();
            t.edificios.push(Edificio { base: 0, alto: (h / paso) as u32, grupo: v + 1, anillos: vec![a] });
        }
        self.celdas.sort_by_key(|c| std::cmp::Reverse(c.3));
        let nac = mismo.unwrap_or_else(|| if self.calma { -1e5 } else { ahora() });
        // El color de la rampa vive a partir de la casilla 400 de la textura de grupos.
        if let Ok(b) = self.motor.subir(&malla::construir(t), ox, oy, paso, lado * 60.0, 1e5, nac) {
            if let Some(v) = self.motor.colmena.replace(b) {
                self.motor.soltar(v);
            }
        }
    }

    // ───────── Rótulos ─────────
    fn rotular(&mut self, vp: &M4) {
        let (w, h) = self.tamano();
        let mut l: Vec<(f64, f64, String, String)> = Vec::new();
        // Nada de rótulos debajo de los paneles.
        if self.cuadro % 15 == 1 || self.tapado.is_empty() {
            self.tapado = ["panel", "ficha", "tiempo", "herramientas"].iter().filter_map(|i| el(i)).map(|e| e.get_bounding_client_rect())
                .filter(|r| r.width() > 0.0).map(|r| [r.left(), r.top(), r.right(), r.bottom()]).collect();
        }
        let mut cajas: Vec<[f64; 4]> = self.tapado.clone();
        let tope = if self.movil { 13 } else { 30 };
        let fino = self.cam.fino() > 0.5;
        let mut nombres = 0;
        // Dónde hay bolas: ni nombres ni lugares deben taparlas.
        let bolas: Vec<(f64, f64)> = if fino && !self.densidad && !self.portada {
            self.grupos.iter().enumerate().filter(|(_, g)| g.alfa > 0.5 && g.suma > 0)
                .filter_map(|(i, g)| self.proyecta(vp, g.x, g.y, 0.0).and_then(|q| self.proyecta(vp, g.x, g.y, self.cota(i, q.2))).map(|q| (q.0, q.1))).collect()
        } else {
            vec![]
        };
        let libre = |x: f64, y: f64, ancho: f64, alto: f64| !bolas.iter().any(|b| (b.0 - x).abs() < ancho / 2.0 + 3.0 && b.1 > y - alto - 3.0 && b.1 < y + 2.0);
        let mut nums: Vec<(f64, f64)> = Vec::new();
        let mut cabe = |x: f64, y: f64, ancho: f64, alto: f64| -> bool {
            let c = [x - ancho / 2.0, y - alto, x + ancho / 2.0, y];
            if c[0] < -40.0 || c[2] > w + 40.0 || c[1] < 0.0 || c[3] > h || cajas.iter().any(|k| c[0] < k[2] + 5.0 && c[2] + 5.0 > k[0] && c[1] < k[3] + 3.0 && c[3] + 3.0 > k[1]) {
                return false;
            }
            cajas.push(c);
            true
        };
        let largo = |s: &str| s.chars().count() as f64 * 7.0 + 22.0;
        if !self.portada {
            let sel = self.sel.map(|i| self.e(i).grupo as usize);
            for (n, &i) in self.ruta.iter().enumerate() {
                let g = self.e(i).grupo as usize;
                let (x, y) = (self.grupos[g].x, self.grupos[g].y);
                if let Some((a, b, p)) = self.proyecta(vp, x, y, 0.0).and_then(|q| self.proyecta(vp, x, y, self.cota(g, q.2))) {
                    let _ = p;
                    let s = format!("<b>{}</b>{}", n + 1, esc(&self.e(i).nombre));
                    if cabe(a, b - 14.0, largo(&self.e(i).nombre) + 20.0, 24.0) {
                        l.push((a, b - 14.0, s, "ruta".into()));
                    }
                }
            }
            if self.densidad {
                for &(x, y, z, n) in self.celdas.iter().take(40) {
                    if let Some((a, b, _)) = self.proyecta(vp, x, y, z) {
                        if n > 1 && cabe(a, b - 6.0, 34.0, 22.0) {
                            l.push((a, b - 6.0, n.to_string(), "celda".into()));
                        }
                    }
                }
            } else {
                let mut g: Vec<usize> = (0..self.grupos.len()).filter(|&i| self.grupos[i].alfa > 0.5 && self.grupos[i].suma > 0).collect();
                g.sort_by_key(|&i| (Some(i) != sel, Some(i) != self.encima, std::cmp::Reverse(self.grupos[i].suma), i));
                let muy_lejos = self.cam.dist > 55_000.0;
                for i in g {
                    if !fino && l.len() >= tope {
                        break;
                    }
                    let s = &self.grupos[i];
                    let Some(q) = self.proyecta(vp, s.x, s.y, 0.0) else { continue };
                    let Some((a, b, _)) = self.proyecta(vp, s.x, s.y, self.cota(i, q.2)) else { continue };
                    let foco = Some(i) == sel || self.encima == Some(i);
                    if s.suma == 1 && self.cam.dist > 6500.0 && !foco {
                        continue;
                    }
                    let (texto, clase, crudo) = if s.suma == 1 || Some(i) == sel {
                        let e = if Some(i) == sel { self.sel.unwrap() } else { *s.miembros.iter().find(|&&m| self.pasa(m, "grupo")).unwrap_or(&s.miembros[0]) };
                        (esc(&self.e(e).nombre), if Some(i) == sel { "sel" } else { "una" }, self.e(e).nombre.clone())
                    } else if muy_lejos {
                        let lugar = &self.e(s.miembros[0]).localidad;
                        (format!("<b>{}</b>{}", s.suma, esc(lugar)), "varias", lugar.clone() + "00")
                    } else {
                        (format!("<b>{}</b>", s.suma), "varias", "00".into())
                    };
                    // De cerca, el número va dentro de la bola y no tapa nada.
                    if fino && clase == "varias" {
                        if a > 0.0 && a < w && b > 0.0 && b < h && !nums.iter().any(|n| (n.0 - a).hypot(n.1 - b) < 10.0) {
                            nums.push((a, b));
                            l.push((a, b, s.suma.to_string(), "num".into()));
                        }
                        continue;
                    }
                    if fino && !foco && (nombres >= tope || !libre(a, b - 4.0 - self.radio(s.suma), largo(&crudo), 24.0)) {
                        continue;
                    }
                    nombres += 1;
                    let extra = 4.0 + self.radio(s.suma);
                    if cabe(a, b - extra, largo(&crudo), 24.0) {
                        l.push((a, b - extra, texto, clase.into()));
                    }
                }
            }
            if self.cam.dist < 13_000.0 && self.sel.is_none() {
                for (n, la, lo) in LUGARES {
                    let (x, y) = a_mundo(la, lo);
                    if let Some((a, b, _)) = self.proyecta(vp, x, y, if n == "Giralda" { 108.0 } else if n == "Torre Sevilla" { 186.0 } else { 26.0 }) {
                        if libre(a, b, largo(n), 18.0) && cabe(a, b, largo(n), 18.0) {
                            l.push((a, b, n.into(), "lugar".into()));
                        }
                    }
                }
            }
        }
        while self.rotulos.len() < l.len() {
            let Some(e) = doc().create_element("div").ok().and_then(|e| e.dyn_into::<HtmlElement>().ok()) else { break };
            if let Some(p) = el("rotulos") {
                let _ = p.append_child(&e);
            }
            self.rotulos.push(Rotulo { e, texto: String::new(), ancho: 0.0, alto: 0.0, visto: false });
        }
        let (parada, dpr) = (self.parada, ventana().device_pixel_ratio());
        for (i, r) in self.rotulos.iter_mut().enumerate() {
            match l.get(i) {
                Some((x, y, s, c)) => {
                    if !r.visto {
                        let _ = r.e.style().set_property("display", "");
                        r.visto = true;
                    }
                    let clave = format!("{c}|{s}");
                    if r.texto != clave {
                        r.e.set_inner_html(s);
                        r.e.set_class_name(c);
                        r.texto = clave;
                        (r.ancho, r.alto) = (r.e.offset_width() as f64, r.e.offset_height() as f64);
                    }
                    let (x, y) = (x - r.ancho / 2.0, y - r.alto * if c == "num" { 0.5 } else { 1.0 });
                    // Sin vuelo de por medio, el texto se apoya en píxeles enteros: en medio píxel sale borroso.
                    let (x, y) = if parada { ((x * dpr).round() / dpr, (y * dpr).round() / dpr) } else { (x, y) };
                    let _ = r.e.style().set_property("transform", &format!("translate({x:.3}px,{y:.3}px)"));
                }
                None if r.visto => {
                    let _ = r.e.style().set_property("display", "none");
                    r.visto = false;
                }
                None => {}
            }
        }
    }

    // ───────── Selección en el mapa ─────────
    pub fn que_hay(&self, x: f64, y: f64, radio: f64) -> Option<usize> {
        if self.densidad || self.portada {
            return None;
        }
        let vp = self.cam.matriz(self.aspecto());
        let mut mejor = (radio, None);
        for (i, g) in self.grupos.iter().enumerate().filter(|g| g.1.alfa > 0.4 && g.1.suma > 0) {
            let Some((ax, ay, p)) = self.proyecta(&vp, g.x, g.y, 0.0) else { continue };
            let Some((bx, by, _)) = self.proyecta(&vp, g.x, g.y, self.cota(i, p)) else { continue };
            let (dx, dy) = (bx - ax, by - ay);
            let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1.0)).clamp(0.0, 1.0);
            // La esfera pesa más que el haz.
            let haz = (x - ax - t * dx).hypot(y - ay - t * dy) * 1.8;
            let bola = (x - bx).hypot(y - by) - self.radio(g.suma);
            let d = haz.min(bola);
            if d < mejor.0 {
                mejor = (d, Some(i));
            }
        }
        mejor.1
    }

    pub fn pulsar_grupo(&mut self, l: usize) {
        let gs = self.miembros_de(l);
        let n: usize = gs.iter().map(|&g| self.grupos[g].activos).sum();
        if n == 1 {
            if let Some(i) = self.encontradas().into_iter().find(|&i| self.e(i).grupo as usize == gs[0] && self.pasa(i, "grupo")) {
                if self.f.grupo.take().is_some() {
                    self.filtrar();
                }
                self.elegir(i, true);
            }
            return;
        }
        let caja = gs.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |c, &g| {
            let g = &self.grupos[g];
            [c[0].min(g.x), c[1].min(g.y), c[2].max(g.x), c[3].max(g.y)]
        });
        let r = (caja[2] - caja[0]).max(caja[3] - caja[1]);
        if gs.len() == 1 || r < 25.0 {
            // Varias empresas en el mismo edificio: la lista enseña cuáles.
            self.f.grupo = Some(l);
            self.sel = None;
            interfaz::ficha(self);
            interfaz::abrir(self, Panel::Empresas);
            self.filtrar();
            let g = &self.grupos[l];
            let (x, y, h) = (g.x, g.y, g.alto);
            self.ir_a_punto(x, y, h);
        } else {
            let d = (r * if self.movil { 2.4 } else { 1.5 }).clamp(750.0, (self.cam.dist * 0.6).max(750.0));
            self.volar(Camara { x: (caja[0] + caja[2]) / 2.0, y: (caja[1] + caja[3]) / 2.0, dist: d, altura: if d < 30_000.0 { 0.6 } else { 0.85 }, ..self.cam });
        }
    }

    pub fn centro(&self) -> (f64, f64) {
        a_latlon(self.cam.x, self.cam.y)
    }
    pub fn por_nombre(&self) -> Vec<usize> {
        let mut v = self.visibles.clone();
        v.sort_by_key(|&i| normalizar(&self.e(i).nombre));
        v
    }
}
