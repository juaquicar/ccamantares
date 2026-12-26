<p align="center"><a href="https://juaquicar.github.io/ccamantares/"><img src="web/portada.jpg" alt="Sevilla en 3D de noche, con una aguja de color sobre la sede de cada empresa" width="900"></a></p>

# Constelación Antares

**[Abrir el mapa](https://juaquicar.github.io/ccamantares/)**

> [!IMPORTANT]
> **Web no oficial.** Proyecto personal e independiente. No pertenece a la Cámara de Comercio de Sevilla ni al Club Cámara Antares, que no lo han encargado ni revisado. El directorio oficial está en [camaradesevilla.com](https://camaradesevilla.com/club-camara-antares/empresas-adheridas/).

Las 380 empresas del Club Cámara Antares (358 adheridas y 24 colaboradoras; dos están en ambos listados) sobre una Sevilla en 3D: cada una es una aguja de luz en su edificio real. Funciona en el navegador, también en el móvil, sin servidor ni librerías de mapas. Está escrito en Rust y compilado a WebAssembly.

## Para qué sirve

| Situación | Qué haces |
|---|---|
| «Necesito un abogado», «quién hace catering» | Lo escribes. Entiende sinónimos, plurales, tildes y una errata |
| «Quiero reducir costes» | Pulsas la necesidad y se encienden las empresas que ayudan en eso |
| «¿Quién del Club tengo al lado?» | *Cerca de mí* ordena por distancia. Tu posición no sale del navegador |
| «Solo las colaboradoras» | Un selector separa adheridas y colaboradoras en la lista, el mapa y la cronología |
| «Voy a visitar a varias» | *Visitas* ordena las paradas y abre el recorrido en Google Maps |
| «¿Con quién me conviene hablar?» | Cada ficha propone socias cercanas que cubren lo que esa empresa no ofrece, y otras parecidas |
| «¿Dónde se concentra el Club?» | El mapa de densidad levanta columnas hexagonales que se afinan al acercarse |
| «¿Cómo ha crecido?» | La cronología enciende las empresas según el año en que apareció su ficha, y *El Club* lista las últimas en llegar |
| Pantalla en una sala o un evento | El modo pantalla recorre las empresas sin parar |
| Llevarse los datos | Lo filtrado se descarga en CSV o GeoJSON |

Cualquier vista se comparte con su enlace: `#empresa=…`, `#listado=colaboradoras`, `#necesito=…`, `#busca=…`, `#ruta=…`.

**Controles.** Arrastrar mueve; rueda o pellizco acerca; botón derecho, `Mayús` o dos dedos giran e inclinan. Teclado: flechas, `+` `−`, `Q` `E`, `/` buscar, `T` luz, `D` densidad, `Esc`.

## Los datos

| Dato | Origen | Ten en cuenta |
|---|---|---|
| Empresas | Directorio público: [adheridas](https://camaradesevilla.com/club-camara-antares/empresas-adheridas/) y [colaboradoras](https://camaradesevilla.com/club-camara-antares/empresas-colaboradoras/) | Foto fija del 25/12/2026 |
| Alta | Fecha de publicación de cada ficha | **Aproximada**: la Cámara no publica la fecha de adhesión. 43 fichas se cargaron de golpe el 26/01/2016 y las bajas no constan |
| Año de constitución | El «Desde AAAA» de cada ficha | 69 no traen un año válido |
| Posición | La del directorio | 21 completadas o corregidas en [`datos/correcciones.json`](datos/correcciones.json), algunas solo a nivel de calle |
| Edificios | Catastro INSPIRE (OSM donde no llega) | La altura se estima por plantas |
| Calles, agua, parques | © colaboradores de OpenStreetMap, ODbL | |
| Límites | Natural Earth | |

No se recogen correos, teléfonos, personas de contacto ni NIF de personas físicas. ¿Eres una de las empresas y quieres corregir o retirar tu ficha? [Abre una incidencia](https://github.com/juaquicar/ccamantares/issues).

## Cómo está hecho

```
crates/nucleo   buscador, afinidad, orden de visitas, proyección y formato binario (sin navegador)
crates/datos    recoge directorio, Catastro y OSM y hornea las teselas
crates/web      motor WebGL2 e interfaz → WebAssembly
web/            página, estilos, fuente y datos horneados
```

- 418.000 volúmenes de edificio en 6 MB: enteros variables, diferencias entre vértices y deflate, en teselas de 1,5 km que se cargan según te mueves.
- Cada pared es una instancia de 16 bytes. De lejos solo se dibujan los edificios más importantes de cada tesela.
- Sombras, tráfico, ventanas y resplandor se calculan en la gráfica. Si el equipo no llega, baja la calidad solo; en reposo pinta la mitad de cuadros.
- Respeta `prefers-reduced-motion`, y la lista ofrece en texto lo mismo que el mapa.

## Compilar

```bash
rustup target add wasm32-unknown-unknown
./construir.sh
python3 -m http.server 8000 --directory web
cargo test --workspace
```

Actualizar los datos (la geografía son unos 600 MB, que quedan en `~/.cache/ccamantares`):

```bash
ANTARES_FRESCO=1 cargo run --release -p antares-datos -- fichas
cargo run --release -p antares-datos -- geografia
cargo run --release -p antares-datos -- mundo
```

`fichas` avisa de las sedes cuya posición no cuadra con su localidad.

## Licencia

© 2026 Juanma Quijada. Código bajo [GNU AGPL-3.0-or-later](LICENSE): puedes usarlo, estudiarlo, cambiarlo y compartirlo; si ofreces una versión modificada en la red, tienes que publicar su código. Si la AGPL no te encaja, hay licencia comercial: escribe por [GitHub](https://github.com/juaquicar).

La licencia cubre el código, **no los datos**: las fichas, marcas y logotipos son de la Cámara y de cada empresa, y la geografía sigue la licencia de su fuente. La fuente Archivo va con [OFL](web/fuentes/OFL.txt).

Para colaborar, lee [CONTRIBUTING.md](CONTRIBUTING.md).
