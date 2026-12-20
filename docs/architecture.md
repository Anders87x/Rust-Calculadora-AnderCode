# Arquitectura de AnderCode Rust

Este proyecto es una colección de ejemplos educativos que comparte un mismo repositorio y paquete Cargo. Se usa una arquitectura modular por funcionalidad, con separación de capas donde aporta valor. No necesitamos un workspace de múltiples crates todavía: podemos adoptarlo si los ejemplos llegan a requerir ciclos de publicación o dependencias independientes.

## Aplicaciones y lógica compartida

- `src/main.rs`: punto de entrada del ejecutable de escritorio `hola_rust`.
- `src/desktop/`: ventana principal, navegación entre las vistas gráficas y manejo de eventos de egui/eframe.
- `src/pokemon/`: cliente asíncrono compartido, modelos, reglas del catálogo y errores de dominio independientes de Axum y egui.
- `src/bin/andercode_web.rs`: punto de entrada de `andercode_web`.
- `src/calculator.rs`: motor y pruebas unitarias independientes de Axum y egui. Lo usan ambas aplicaciones.
- `src/lib.rs`: declara los módulos y habilita las aplicaciones mediante las características opcionales `desktop` y `web`; ambas activan las características comunes `pokeapi`, `game` y `ollama`.
- `src/ollama.rs`: cliente asíncrono, prompt, parámetros, DTO y errores de Ollama, independiente de Axum y egui.
- `src/game/`: definición del escenario compartida y motor Rust independiente de la interfaz gráfica.

## Servidor web

```mermaid
flowchart TD
    Browser[Navegador] --> App[Router Axum]
    App --> Portal[Módulo portal]
    App --> CalcAPI[Módulo calculadora]
    CalcAPI --> CalcCore[Motor calculator.rs]
    App --> Controller[Kanban: controller]
    Controller --> Service[Kanban: service]
    Service --> Repo[Kanban: repository]
    Repo --> DB[(SQLite)]
    App --> Pokemon[Pokédex: controller]
    Pokemon --> PokeService[Servicio y caché]
    PokeService --> External[PokéAPI vía reqwest]
    App --> Lab[Laboratorio de Rust]
    Lab --> Playground[Rust Playground remoto]
    App --> OllamaAPI[Módulo Ollama]
    OllamaAPI --> OllamaClient[Cliente compartido / ollama.rs]
    OllamaClient --> Ollama[Ollama local / Qwen3]
    App --> Docs[Swagger UI / OpenAPI]
    Desktop[Aplicación de escritorio] --> Menu[Menú principal egui]
    Menu --> CalcCore
    Menu --> OllamaNative[Chat Ollama egui]
    OllamaNative --> OllamaWorker[Runtime Tokio y canal de respuestas]
    OllamaWorker --> OllamaClient
    Menu --> ChispaNative[Chispa egui]
    ChispaNative --> GameEngine[Motor Rust]
    GameEngine --> GameLevel[Nivel JSON incorporado]
    App --> GameAPI[API nivel Chispa]
    GameAPI --> GameLevel
    Menu --> NativePoke[Vista Pokédex egui]
    NativePoke --> Worker[Runtime Tokio y canal de resultados]
    Worker --> PokeService
```

- `config.rs`: dirección de escucha y ubicación de SQLite, configurables sin cambiar el código.
- `app.rs`: combina routers de módulos y configura el límite del cuerpo HTTP.
- `docs.rs`: combina las especificaciones OpenAPI de cada módulo y sirve Swagger UI.
- `shared/database.rs`: apertura de conexiones SQLite con espera de bloqueo, WAL y ejecución de E/S síncrona en hilos de bloqueo de Tokio.
- `shared/error.rs`: formato y conversión común de errores de la API.
- `modules/`: contiene los ejemplos web. No coloca reglas de negocio o SQL directamente en el arranque del servidor.
- `web/`: recursos de interfaz agrupados por ejemplo. Se incorporan al ejecutable en la compilación usando `include_str!`; no es necesario copiar los recursos junto al EXE.

## Portal de proyectos

El módulo `portal.rs` sirve la landing desde `web/portal/`. Su HTML organiza cada ejemplo en una sección independiente, conserva la demo de cálculo y enlaza a Kanban, Pokédex, Chispa, Laboratorio, Ollama y Swagger. Los recursos propios se integran mediante `include_str!` e `include_bytes!`, de modo que la página principal no depende de un CDN. Para añadir otra sección, registra su enlace en la navegación, en el índice y en la lista de proyectos, y comprueba que los ID y las rutas sean únicos.

## Capas de un ejemplo con base de datos: Kanban

| Archivo | Responsabilidad |
|---|---|
| `mod.rs` | Une las rutas de UI y API, registra el estado de SQLite y expone la inicialización del módulo. |
| `controller.rs` | Extrae parámetros y JSON, devuelve respuestas HTTP y declara los endpoints Swagger. |
| `service.rs` | Aplica validaciones, normaliza datos y coordina las operaciones del repositorio. |
| `models.rs` | Entidades y DTO de entrada/salida con Serde y esquemas OpenAPI. |
| `repository.rs` | Consultas parametrizadas, transacciones y transformación de filas a entidades. |
| `schema.sql` | Creación de tablas e índices cuando no existen. |

La dirección de llamadas es controlador → servicio → repositorio. El servicio no depende de extractores HTTP, y el repositorio no conoce rutas ni vistas. Ambos comparten el tipo de error de la API; es una separación pragmática para el proyecto educativo actual, no una arquitectura hexagonal estricta.

## Ejemplo con API externa: Pokédex

`src/pokemon/` contiene el servicio, modelos y errores independientes de HTTP entrante. El cliente HTTPS (`reqwest`) utiliza una caché por recurso en memoria. El listado limita identificadores a 1–150 y obtiene los tipos bajo demanda sin realizar 150 llamadas de detalle. El adaptador `src/web/modules/pokemon/controller.rs` convierte los errores de dominio a respuestas HTTP y documenta las rutas en Swagger. Los modelos derivan OpenAPI sólo con la característica `web`.

El escritorio reutiliza el mismo servicio de forma directa, sin una API local. `pokemon_worker.rs` crea el runtime Tokio al acceder a la Pokédex, ejecuta peticiones en segundo plano y comunica resultados al hilo gráfico mediante canales. Al cambiar el tipo o cerrar una ficha se descarta la consulta anterior. Egui recibe una solicitud de repintado al terminar cada petición. Las miniaturas usan sprites y el detalle muestra arte oficial, ambos cargados con egui_extras. `pokemon_images.rs` centraliza el estado de carga, los mensajes de error, el tiempo máximo de espera de 20 segundos y la limpieza de caché para reintentos.

## Ejemplo de IA local: Ollama

El módulo `src/ollama.rs` encapsula el cliente reqwest, el prompt en español, las opciones del modelo, validaciones, DTO y errores del dominio. Se compila con la característica `ollama` y no depende de egui ni de Axum. Los DTO derivan OpenAPI únicamente con la característica `web`. Se usa el destino fijo `127.0.0.1:11434` y el modelo `qwen3:4b`, sin proxies ni redirecciones; se comprueba `/api/tags` y se conversa mediante `/api/chat` sin streaming. Se valida el JSON final con el campo `respuesta` para no publicar la respuesta cruda.

El adaptador `src/web/modules/ollama/mod.rs` solo gestiona las rutas, restricciones HTTP de loopback y la conversión de errores a respuestas Axum. `GET /api/ollama/configuracion` permite consultar los parámetros compartidos sin contactar Ollama. Los endpoints web y su contrato JSON se conservan.

`src/desktop/ollama_view.rs` usa el cliente de manera directa y un runtime Tokio de creación diferida. Un canal comunica el resultado al hilo gráfico y solicita un repintado; la espera no bloquea la ventana. El historial completo se conserva en memoria de la aplicación, pero el cliente recibe únicamente los pares recientes que respetan los límites de tamaño. La ventana **Ver prompt y parámetros** lee exactamente la configuración del cliente sin una API web. La web y el escritorio no comparten historial ni almacenan mensajes en SQLite. Las pruebas usan Ollama simulado en web y ejercitan la lógica compartida y la vista nativa en modo headless.

## Ventana principal nativa

`src/desktop/app.rs` implementa un único `eframe::App` con un estado de navegación (`Screen`). Las vistas `CalculatorView`, `PokemonView`, `GameView` y `OllamaView` permanecen en memoria, por lo que regresar al inicio no reinicia el historial, los filtros, la partida o la conversación. Chispa se pausa al salir de su pantalla. La paleta de colores y el marco de tarjetas están en `theme.rs`.

El catálogo nativo calcula las columnas y filas a partir del espacio disponible, con hasta 12 tarjetas por página. Cada tarjeta tiene un rectángulo reservado y pinta su contenido dentro de él, evitando que la imagen o el texto amplíen la columna. La ficha y el catálogo admiten desplazamiento vertical. Las pruebas de layout headless verifican que las tarjetas caben en distintos tamaños de panel.

Cada ejemplo tiene una función de presentación propia. Para registrar un nuevo ejemplo de escritorio, añade su vista y estado, una variante en `Screen` y su acceso desde la navegación y las tarjetas del inicio. Las pruebas headless ejecutan los layouts de egui con datos locales, sin realizar consultas de Internet. Las pruebas del cliente PokéAPI levantan una API HTTP simulada en las pruebas web.

## Chispa: juego web y de escritorio

`src/web/modules/juego/mod.rs` registra HTML, CSS, JS y la API `GET /api/juego/nivel`, cuya respuesta usa los modelos compartidos de `src/game/mod.rs` con Serde y ToSchema. La geometría y entidades originales están en `web/juego/level.json`, incorporado al binario mediante `include_str!`. La validación del mapa se comprueba con una prueba Rust. El cliente Canvas ejecuta la simulación con paso fijo de 1/120 s, separada del renderizado; usa eventos de teclado y puntero, interrumpe la partida cuando la pestaña pierde foco y no consulta al servidor en cada fotograma. Las pruebas de física se ejecutan con `node --test tests/juego.test.cjs`. Las puntuaciones web se guardan localmente en el navegador; no hay clasificación compartida ni cambios a SQLite.

En escritorio, `src/game/engine.rs` implementa la simulación Rust con las mismas constantes, geometría y reglas. El núcleo no depende de egui ni de Axum. `src/desktop/game_view.rs` administra entrada, reloj, pausa, HUD y navegación; `game_art.rs` dibuja el escenario mediante Painter, ajustado a la ventana sin distorsión. Los récords nativos son por modo y por sesión. Las pruebas Rust verifican incluso las mismas secuencias de saltos que completan el juego Canvas; la característica `game` permite probar el motor aislado.

## Logs y diagnóstico

`src/logging.rs` configura `env_logger` sobre la fachada `log` una vez al iniciar cada binario. Los niveles INFO, DEBUG, WARN y ERROR se seleccionan mediante `RUST_LOG`, sin modificar las vistas. La aplicación registra navegación, consultas HTTP y tiempos de respuesta, fallos y reintentos de imágenes. Los eventos de imágenes y paginación se registran en cambios de estado, no en cada frame. En Windows, la característica `console` permite conservar la consola de diagnóstico en release; el ejecutable normal permanece sin consola. El núcleo de calculadora sigue sin dependencias opcionales.

## Añadir un ejemplo

1. Crea un archivo en `src/web/modules/` si es una API pequeña, o una carpeta propia con `mod.rs`, controlador, servicio, modelos y repositorio si necesita persistencia.
2. Decláralo en `src/web/modules/mod.rs`. Expón su función `router()` y combina el router desde `src/web/app.rs`.
3. Si usa SQLite, añade el esquema al módulo, reutiliza `shared/database.rs` y registra la inicialización explícita en `src/web/mod.rs`. No borres tablas existentes para actualizar el esquema; cuando se necesiten cambios de columnas, añade migraciones versionadas.
4. Si tiene HTML/CSS/JS, crea su propia carpeta en `web/`, inclúyelos desde el módulo y define rutas sin colisiones.
5. Declara las operaciones con `#[utoipa::path(...)]` y los modelos con `ToSchema`. Genera un OpenApi del módulo y agrégalo en `src/web/docs.rs`.
6. Añade un enlace desde `web/portal/index.html`.
7. Escribe pruebas unitarias de lógica y, si usa persistencia, pruebas del repositorio. Actualiza la verificación HTTP de GitHub Actions.

Para ejemplos de escritorio, organiza cada vista en `src/desktop/`. Si un motor se comparte con la web, mantenlo fuera de las capas de interfaz y decláralo en `src/lib.rs`.

## Verificación

```powershell
cargo test --no-default-features
cargo test
cargo test --no-default-features --features web
cargo run --no-default-features --features web --bin andercode_web
```

- El esquema original de Kanban permanece intacto. La inicialización es idempotente.
- Las URL públicas y los dos binarios no cambian.
- El servidor sigue escuchando en `127.0.0.1:3000` por defecto; el Kanban aún no tiene autenticación.
- GitHub Actions prueba que el CRUD conserva sus datos después de reiniciar el servidor.


