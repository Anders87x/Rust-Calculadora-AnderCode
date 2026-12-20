# AnderCode — Rust 🦀

Aplicaciones sobre el proyecto original `hola_rust`: una suite de escritorio con egui/eframe y un portal con Axum/Tokio. Ambas interfaces reutilizan el motor de cálculo, el cliente de PokéAPI, el escenario de Chispa y el cliente de Ollama. El portal incluye además un Kanban con SQLite. La aplicación de escritorio no requiere tecnologías web.

## Portal principal de AnderCode

El portal web agrupa los ejemplos en ocho secciones: laboratorio de Rust, IA local con Ollama, calculadora (demo interactiva), Kanban, Pokédex, Chispa, aplicaciones nativas y documentación Swagger. Tiene enlaces rápidos a cada proyecto, diseño adaptable y recursos integrados en el ejecutable. Las vistas del Kanban, Pokédex y escritorio son ilustraciones con datos de ejemplo; la vista de Chispa se generó con el renderizador del propio juego. No requiere cargar imágenes de terceros en la landing.

El [logotipo oficial de Rust (versión white-outline)](https://github.com/rust-lang/rust-artwork/blob/main/logo/rust-logo-white-outline.svg) se distribuye sin modificaciones bajo [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) y pertenece al Rust Project. Rust es una marca de la Rust Foundation; este portal educativo de AnderCode no es oficial ni está afiliado a ella.

```powershell
cargo run --no-default-features --features web --bin andercode_web
```

Abre [http://127.0.0.1:3000](http://127.0.0.1:3000).

## Aplicación de escritorio

Al abrir `hola_rust.exe` (o ejecutar `cargo run`), el menú principal permite acceder a **Calculadora**, **Pokédex**, **Chispa** e **IA local (Ollama)**. Las cuatro pantallas comparten una única ventana nativa. El menú superior permite cambiar de aplicación sin perder el historial de la calculadora, los filtros del catálogo o la partida de Chispa (que se pausa automáticamente), ni la conversación con Qwen3.

### Calculadora

- Suma, resta, multiplicación y división.
- Números decimales, cambio de signo y porcentaje simple (x / 100).
- C para limpiar la operación y DEL para borrar el último carácter.
- Operaciones encadenadas de izquierda a derecha, como en una calculadora básica.
- Historial de las últimas 50 operaciones de la sesión; pulsa un resultado para recuperarlo.
- Botones y teclado físico, copia del resultado y control de la división entre cero.
- Ventana de Windows independiente; la compilación release no muestra la consola.

El cálculo utiliza `f64` con redondeo de presentación. No es una calculadora financiera ni científica de precisión arbitraria. El historial no se guarda al cerrar la aplicación.

### Pokédex de escritorio

- Catálogo de los primeros 150 Pokémon, miniaturas de sprites y ficha con ilustración, tipos, medidas, habilidades y estadísticas.
- Búsqueda por nombre o número, filtro por tipo, ordenamiento y hasta 12 Pokémon por página; las filas y columnas se adaptan al tamaño de la ventana y el contenido tiene desplazamiento vertical.
- Consultas HTTPS directas a PokéAPI desde Rust, sin iniciar `andercode_web` ni instalar un navegador.
- Las consultas se ejecutan en un runtime Tokio de dos hilos, iniciado al entrar por primera vez a Pokédex. La ventana permanece interactiva al esperar respuestas; hay estados de carga, error y reintento.
- Las imágenes se cargan de forma asíncrona con egui_extras. Las miniaturas y fichas se cachean durante la sesión. Las imágenes muestran su estado de carga, y si fallan o superan 20 segundos de espera se muestra «Sin imagen». Usa Recargar en el catálogo o Recargar imagen en la ficha para reintentarlas. Se necesita Internet para los datos e imágenes que todavía no se hayan consultado. La calculadora sigue funcionando sin conexión.

### Chispa: Ruta del Cobre de escritorio

Selecciona **Chispa** desde el menú de `hola_rust.exe`. El juego se ejecuta de forma nativa usando Rust y el Painter de egui, sin navegador, servidor web, JavaScript ni conexión a Internet.

- Reutiliza el nivel original incluido en `web/juego/level.json`, con 25 cristales, drones, obstáculos, punto de control y baliza.
- Modos Exploración y Carrera automática, tres vidas, puntuación y récord por modo durante la sesión.
- Física a paso fijo de 1/120 s independiente del renderizado. El escenario se adapta al tamaño de la ventana conservando su proporción.
- Al cambiar de pantalla o perder el foco, se pausa la partida; puedes continuar al regresar.
- Controles: A/D o flechas izquierda/derecha para mover; Espacio/W/flecha arriba para saltar; P o Escape para pausa; R para reiniciar. También hay botones para jugar, pausar y reiniciar.
- Los eventos importantes se muestran en los logs de Rust. En esta versión los récords de escritorio se conservan en memoria hasta cerrar la aplicación; los del juego web continúan en localStorage.

Prueba solo el motor y el mapa, sin egui ni servidor web:

```powershell
cargo test --no-default-features --features game
```

### IA local con Ollama de escritorio

En el menú de `hola_rust.exe`, selecciona **IA local**. Abre Ollama en la misma PC y comprueba que `qwen3:4b` aparezca al ejecutar `ollama list`. Si no está instalado, usa `ollama pull qwen3:4b`. No es necesario iniciar `andercode_web` ni abrir un navegador.

- Chat nativo en español, comprobación de conexión, sugerencias de preguntas, nuevo chat, copia de respuestas, tiempo y tokens.
- El historial de la ventana se conserva mientras navegas por los demás ejemplos. No se comparte con la pestaña web ni se escribe en SQLite. Se envían hasta cinco pares previos más la pregunta actual, con los mismos límites de tamaño de la web.
- El modelo, el system prompt, el sufijo `/no_think`, los parámetros y la validación JSON se comparten en `src/ollama.rs`. **Ver prompt y parámetros** abre una ventana de solo lectura con botones para copiar ambos.
- Un runtime Tokio se inicia al entrar en la vista por primera vez. Las consultas se resuelven en segundo plano sin bloquear egui; se muestra el estado de generación y se restaura la pregunta si falla.
- Usa **Enviar** o Ctrl+Enter. Las respuestas se reciben completas (sin streaming). No se inician Ollama ni se descargan modelos de manera automática.
- El mismo modelo y servicio se usan desde la versión web, pero cada aplicación conserva su propia conversación en memoria.

## Requisitos en Windows

- Rust estable actualizado (Rustup y Cargo).
- Microsoft C++ Build Tools, con el componente Desktop development with C++ y Windows SDK.
- Controlador gráfico compatible con OpenGL.
- Visual Studio Code con rust-analyzer (recomendado).

## Ejecutar

Desde la raíz del repositorio:

```powershell
rustup update stable
cargo run
```

Cargo descargará las dependencias y actualizará `Cargo.lock` en el primer arranque.

## Compilar el ejecutable

```powershell
cargo build --release
.\target\release\hola_rust.exe
```

El ejecutable estará en `target/release/hola_rust.exe`. En Windows, la versión release se abre sin mostrar la consola. El sistema destino necesita una arquitectura y dependencias de ejecución compatibles.

## Logs y depuración (Windows)

Al ejecutar `cargo run`, la terminal de VS Code muestra mensajes con fecha, nivel y módulo. Se usa `log` y `env_logger`, y el nivel predeterminado es `info` para nuestro proyecto y `warn` para las dependencias.

```powershell
# Información de inicio, navegación y consultas; advertencias y errores:
cargo run

# Más detalle: caché, paginación, imágenes y peticiones.
$env:RUST_LOG = "warn,hola_rust=debug"
cargo run

# Solo advertencias y errores:
$env:RUST_LOG = "warn"
cargo run

# Restaurar la configuración predeterminada:
Remove-Item Env:RUST_LOG -ErrorAction SilentlyContinue
```

Para ver los logs también en la versión optimizada de escritorio:

```powershell
cargo run --release --features console
```

La versión normal `cargo build --release` sigue ocultando la consola en Windows. Estos logs se escriben en la salida de error estándar de la terminal, no en un archivo. El servidor web también inicializa el mismo sistema de logging para las consultas compartidas de PokéAPI.

## Pruebas de la lógica

```powershell
cargo test
```

## Atajos

| Tecla | Acción |
|---|---|
| 0–9 | Ingresar un número |
| . o , | Separador decimal |
| + - * / | Operaciones |
| % | Porcentaje simple |
| Enter o = | Calcular |
| Escape o Delete | Limpiar |
| Backspace | Borrar |

## Aplicación web de AnderCode

La web presenta la marca, este proyecto y las tecnologías utilizadas. Incluye una demo interactiva de la calculadora: el navegador envía las teclas en JSON a una API y Rust ejecuta las operaciones usando `calculator.rs`.

### Iniciar la web

```powershell
cargo run --no-default-features --features web --bin andercode_web
```

Abre [http://127.0.0.1:3000](http://127.0.0.1:3000) en el navegador. Para detener el servidor, pulsa Ctrl+C.

El servidor enlaza por defecto solo a la interfaz local. Si el puerto 3000 está ocupado, puedes cambiarlo sin modificar el código:

```powershell
$env:ANDERCODE_WEB_ADDR = "127.0.0.1:8080"
cargo run --no-default-features --features web --bin andercode_web
```

### Rutas

| Método | Ruta | Descripción |
|---|---|---|
| GET | / | Landing de AnderCode |
| GET | /styles.css | Estilos de la web |
| GET | /app.js | Eventos de la demo |
| GET | /api/proyecto | Información de la aplicación |
| POST | /api/calcular | Ejecutar una secuencia de teclas en Rust |

Ejemplo desde PowerShell:

```powershell
Invoke-RestMethod -Uri "http://localhost:3000/api/calcular" -Method Post -ContentType "application/json" -Body '{"keys":["1","2","×","7","="]}'
```

Resultado esperado: `84`. Cada solicitud usa una calculadora independiente; no se guardan operaciones en el servidor. La demo limita la cantidad de teclas a 256, y C reinicia la secuencia.

### Compilar y probar la web

```powershell
cargo test --no-default-features --features web
cargo build --release --no-default-features --features web --bin andercode_web
.\target\release\andercode_web.exe
```

Los recursos HTML, CSS y JavaScript se incluyen en el ejecutable al compilar. Las características opcionales de Cargo permiten compilar el servidor sin eframe. `cargo run` continúa iniciando la aplicación de escritorio.

## Tablero Kanban con SQLite

Desde el portal entra en **Kanban** o abre [http://127.0.0.1:3000/kanban](http://127.0.0.1:3000/kanban).

- CRUD de tareas con título, descripción, prioridad y estado.
- Tres columnas: Pendiente, En progreso y Completado.
- Arrastrar y soltar entre columnas en escritorio, selector de estado en cualquier pantalla.
- Búsqueda, filtro de prioridad y contadores.
- Guardado automático en SQLite mediante `rusqlite` (SQLite incorporado, no requiere instalar un servicio de base de datos).

El comando del servidor web permanece igual:

```powershell
cargo run --no-default-features --features web --bin andercode_web
```

Al iniciar se crea automáticamente el archivo `data/kanban.sqlite3` en el directorio de trabajo. El esquema se aplica sin eliminar tareas existentes. La base de datos y sus archivos auxiliares están ignorados por Git. No borres el archivo si deseas conservar tus tareas. Para hacer una copia sencilla, detén el servidor y copia el archivo (conserva también los archivos auxiliares si existen).

Ruta de base de datos opcional:

```powershell
$env:ANDERCODE_KANBAN_DB = "C:\\datos\\kanban.sqlite3"
cargo run --no-default-features --features web --bin andercode_web
```

### API Kanban

| Método | Ruta | Operación |
|---|---|---|
| GET | /kanban | Interfaz del tablero |
| GET | /api/kanban/tareas | Listar tareas |
| POST | /api/kanban/tareas | Crear tarea |
| PUT | /api/kanban/tareas/{id} | Editar tarea |
| PATCH | /api/kanban/tareas/{id}/estado | Cambiar estado |
| DELETE | /api/kanban/tareas/{id} | Eliminar tarea |

Los estados válidos son `todo`, `doing` y `done`, y las prioridades `low`, `medium` y `high`. Ejemplo de creación:

```powershell
$task = @{ title = "Aprender Rust"; description = "Probar el tablero"; priority = "medium"; status = "todo" } | ConvertTo-Json
Invoke-RestMethod -Uri "http://127.0.0.1:3000/api/kanban/tareas" -Method Post -ContentType "application/json" -Body $task
```

El tablero está pensado para uso local y no incorpora autenticación ni usuarios separados. El servidor sigue escuchando en `127.0.0.1` de forma predeterminada; no lo expongas públicamente sin añadir acceso autenticado y controles de seguridad.

## Pokédex: consumo de una API externa

Abre [http://127.0.0.1:3000/pokemon](http://127.0.0.1:3000/pokemon) desde el enlace **Pokédex** del portal.

- Catálogo del #001 al #150, imágenes, paginación y ordenamiento por nombre o número.
- Búsqueda por nombre parcial o número exacto (incluidos ceros iniciales) y filtro por tipo.
- Ficha con tipos, altura, peso, experiencia, habilidades y estadísticas base.
- Rust consulta [PokéAPI](https://pokeapi.co/) con `reqwest` y TLS; el navegador consulta únicamente la API local para los datos. Las imágenes se cargan desde el repositorio público de sprites de PokéAPI.
- Caché en memoria de lista, tipos y detalles por recurso; las fichas se cargan solo al abrirlas. Se reinicia al cerrar el servidor. Se requiere Internet para las primeras consultas y para las imágenes. No se necesita clave de API ni cambios en SQLite.

| Método | Ruta | Descripción |
|---|---|---|
| GET | /pokemon | Catálogo web |
| GET | /api/pokemon | Lista de 150 Pokémon |
| GET | /api/pokemon?q=pikachu&tipo=electric | Búsqueda y filtro por tipo combinables; tipo en inglés |
| GET | /api/pokemon/25 | Ficha de Pikachu |

```powershell
Invoke-RestMethod "http://localhost:3000/api/pokemon?tipo=electric"
Invoke-RestMethod "http://localhost:3000/api/pokemon/25"
```

En caso de fallo de PokéAPI, el servidor devuelve HTTP 502 y la interfaz permite reintentar. El módulo tiene pruebas con un servidor HTTP simulado, sin depender de la red pública.

## Laboratorio interactivo de fundamentos de Rust

Abre `http://127.0.0.1:3000/laboratorio` desde el portal (o la dirección que imprima el servidor):

```powershell
cargo run --no-default-features --features web --bin andercode_web
```

- 13 temas y 39 programas completos, explicaciones sencillas, salida esperada y retos.
- Editor editable, búsqueda por tema, restauración, copia y consola de stdout/stderr. Ctrl/Cmd + Enter ejecuta.
- Los borradores se conservan mientras la pestaña permanece abierta. No se guardan en SQLite ni en el servidor.
- `POST /api/laboratorio/ejecutar` envía código a Rust Playground (Rust estable, edición 2024). **Nunca se llama a rustc ni a ejecutables del usuario en el servidor.** Requiere Internet y disponibilidad del proveedor; no introducir datos sensibles. No se admite stdin interactivo. Límite de 8 KiB de código, 40 segundos de espera HTTP, 128 KiB de respuesta, dos solicitudes simultáneas y una nueva solicitud por segundo.
- Diseñado para aprendizaje local. Para exponerlo públicamente, añade autenticación, cuotas por usuario, protección contra abuso y revisa las condiciones del proveedor; los límites globales del ejemplo no sustituyen esas medidas.
- El catálogo está en `web/laboratorio/lessons.json`; las rutas y el cliente remoto están en `src/web/modules/laboratorio/mod.rs`; Swagger documenta la API.
- Para verificar todos los ejemplos con Rust local: `node tests/check-rust-examples.cjs` (requiere Node y rustc estable).

## IA local con Ollama (Qwen3)

Este ejemplo conecta el navegador con Ollama mediante una API REST en Rust. Usa el modelo fijo `qwen3:4b` y la dirección local `http://127.0.0.1:11434`; no necesita API key. Ollama debe ejecutarse **en la misma computadora que el servidor Rust**, no en una computadora diferente.

1. Abre Ollama en Windows. Si el servidor no está activo, ejecuta `ollama serve` en otra terminal (no es necesario si la app ya lo inició).
2. Verifica el modelo con `ollama list`. Si no aparece, ejecuta `ollama pull qwen3:4b`.
3. Ejecuta el portal:

```powershell
cargo run --no-default-features --features web --bin andercode_web
```

4. Abre [http://127.0.0.1:3000/ollama](http://127.0.0.1:3000/ollama), comprueba la conexión y comienza a conversar. Si tenías una conversación de la versión anterior, pulsa **Nuevo chat** para evitar que las respuestas viejas en inglés influyan en el contexto.

La API consulta `GET /api/tags` y utiliza `POST /api/chat` de Ollama con `stream: false` y `think: false`. Rust añade en cada consulta un mensaje de sistema que solicita español, respuesta directa y salida JSON con el campo `respuesta`, además de `/no_think` para Qwen3. Se utiliza temperatura 0.2 para favorecer consistencia. El cliente compartido `src/ollama.rs` valida la respuesta estructurada y no muestra texto crudo ni bloques de razonamiento; si el modelo no respeta el formato, indica un error en español. El frontend espera el resultado completo y muestra el tiempo y tokens cuando están disponibles. Conserva el chat en memoria de la pestaña y envía hasta cinco pares previos más la pregunta actual, dentro de 12 KiB. Los mensajes no se almacenan en SQLite ni se imprimen en los logs del servidor. El modelo tiene contexto de 4096 tokens, límite de generación de 512 tokens y permanece cargado dos minutos tras responder. El primer mensaje puede tardar si el modelo debe cargarse.

- Abre **Prompt del sistema y parámetros de Qwen3** en la página para ver y copiar las instrucciones exactas de Rust, incluso si Ollama no está iniciado. Es una vista de solo lectura.
- `GET /api/ollama/configuracion`: configuración educativa del chat, sin mensajes del usuario ni conexión con el modelo.
- `GET /api/ollama/estado`: consulta si Ollama está disponible y si existe el modelo.
- `POST /api/ollama/chat`: recibe `{"messages":[{"role":"user","content":"Hola"}]}`. Devuelve modelo, texto, duración y tokens.
- Las operaciones están documentadas en Swagger. El servidor Rust solo las habilita si escucha en loopback; usa localhost, 127.0.0.1 o [::1]. No se admiten hosts ajenos, orígenes externos, direcciones Ollama arbitrarias o modelos elegidos por el navegador. Se procesa una consulta simultánea y el timeout es de 180 segundos.

No publiques Ollama ni este chat de ejemplo directamente en Internet. No modifica la configuración de Ollama ni descarga modelos automáticamente. Las consultas a modelos locales no necesitan Internet después de la descarga; consulta la [FAQ de Ollama](https://docs.ollama.com/faq) si deseas deshabilitar todas sus funciones cloud para tu instalación.

## Chispa: Ruta del Cobre (juego web)

Abre [http://127.0.0.1:3000/juego](http://127.0.0.1:3000/juego) o pulsa **Juego** en el portal principal. Es un escenario original con estilo pixel art y gráficos dibujados en Canvas, sin recursos externos.

- Exploración: flechas izquierda/derecha (o A/D) para caminar y Espacio (o W/flecha arriba) para saltar.
- Carrera automática: el robot avanza continuamente y tú controlas el salto.
- Cristales, drones, púas, precipicios, tres vidas, punto de control, meta, pausa (P/Escape) y reinicio (R).
- Controles táctiles y récord por modo guardado en localStorage del navegador. Las puntuaciones son locales, no se envían al servidor.
- Rust/Axum sirve la página y la configuración tipada del nivel desde `GET /api/juego/nivel`; JavaScript ejecuta física, renderizado y colisiones en Canvas con paso fijo a 120 Hz. Una vez cargado el nivel, se puede jugar sin conexión al servidor; volver a cargar la página sí requiere que el servidor esté disponible.
- El nivel vive en `web/juego/level.json`; se incluye en el ejecutable con `include_str!`. El endpoint tiene documentación Swagger.

```powershell
cargo run --no-default-features --features web --bin andercode_web
```

Pruebas de la simulación (Node.js, opcional para desarrollo, no requerido para jugar):

```powershell
node --test tests/juego.test.cjs
```

## Documentación OpenAPI + Swagger UI

La documentación se genera en Rust mediante `utoipa` y se visualiza con Swagger UI. Desde el portal principal y el tablero Kanban encontrarás el enlace **Swagger API**.

- Interfaz: [http://127.0.0.1:3000/swagger-ui/](http://127.0.0.1:3000/swagger-ui/)
- Acceso corto: [http://127.0.0.1:3000/swagger](http://127.0.0.1:3000/swagger)
- Especificación OpenAPI JSON: [http://127.0.0.1:3000/api-docs/openapi.json](http://127.0.0.1:3000/api-docs/openapi.json)

Incluye las operaciones de Kanban, calculadora, Pokédex, juego e información del proyecto. Selecciona un método, pulsa **Try it out**, introduce los parámetros o el JSON y pulsa **Execute**. Las operaciones de escritura de Kanban modifican la base de datos real, así que utiliza tareas de prueba.

La documentación se declara junto a cada handler mediante `#[utoipa::path(...)]` y los modelos mediante `#[derive(ToSchema)]`. Al añadir o modificar un endpoint, actualiza sus atributos y recompila el servidor. Swagger UI se incluye mediante la característica `vendored` de `utoipa-swagger-ui`, evitando la descarga de sus recursos desde una CDN durante la ejecución.

Para comprobar la documentación en las pruebas:

```powershell
cargo test --no-default-features --features web
```

## Organización del proyecto

El repositorio usa una arquitectura modular dentro de un único paquete Cargo. Cada ejemplo web tiene sus propias rutas y recursos; los ejemplos con persistencia separan además los controladores, casos de uso y consultas SQL.

```text
hola_rust/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── docs/
│   └── architecture.md         # Guía de organización y nuevos ejemplos
├── src/
│   ├── main.rs                 # Entrada del ejecutable de escritorio
│   ├── lib.rs                  # Biblioteca y características Cargo
│   ├── calculator.rs           # Motor de cálculo compartido
│   ├── ollama.rs               # Cliente y prompt compartidos de Ollama
│   ├── logging.rs              # Configuración compartida de logs
│   ├── bin/
│   │   └── andercode_web.rs    # Entrada del servidor web
│   ├── desktop/
│   │   ├── mod.rs
│   │   ├── app.rs              # Ventana principal y navegación
│   │   ├── calculator_view.rs  # Calculadora egui
│   │   ├── game_view.rs        # Entrada, estado y HUD de Chispa
│   │   ├── game_art.rs         # Renderizador nativo de Chispa
│   │   ├── ollama_view.rs      # Chat nativo, tareas y prompt
│   │   ├── pokemon_view.rs     # Catálogo y ficha egui
│   │   ├── pokemon_images.rs   # Estado y reintentos de imágenes
│   │   ├── pokemon_worker.rs   # Consultas fuera del hilo gráfico
│   │   └── theme.rs            # Paleta común
│   ├── game/                   # Nivel compartido y simulación nativa
│   │   ├── mod.rs              # Modelos de nivel y JSON incorporado
│   │   └── engine.rs           # Física, colisiones y reglas
│   ├── pokemon/                # Cliente PokéAPI compartido
│   │   ├── mod.rs
│   │   ├── models.rs
│   │   ├── service.rs          # HTTP asíncrono, reglas y caché
│   │   └── error.rs            # Errores sin dependencia de Axum
│   └── web/
│       ├── mod.rs               # Arranque del servidor
│       ├── config.rs            # Configuración y variables de entorno
│       ├── app.rs               # Composición de rutas
│       ├── docs.rs              # Agregación de Swagger / OpenAPI
│       ├── shared/
│       │   ├── mod.rs
│       │   ├── database.rs      # Conexiones SQLite y E/S bloqueante
│       │   └── error.rs         # Respuestas JSON de error
│       └── modules/
│           ├── mod.rs
│           ├── portal.rs
│           ├── calculator.rs    # API de la calculadora
│           ├── juego/          # Página, modelos y API del nivel
│           │   └── mod.rs
│           ├── ollama/         # Adaptador web de Ollama local
│           │   └── mod.rs
│           ├── laboratorio/    # Temario y ejecución remota
│           │   └── mod.rs
│           ├── pokemon/        # Adaptador HTTP del cliente compartido
│           │   ├── mod.rs
│           │   └── controller.rs
│           └── kanban/
│               ├── mod.rs       # Registro y composición del módulo
│               ├── controller.rs
│               ├── service.rs
│               ├── models.rs
│               ├── repository.rs
│               └── schema.sql
├── web/
│   ├── portal/                 # index.html, styles.css, app.js y assets/
│   ├── kanban/                 # index.html, styles.css, app.js
│   ├── pokemon/                # index.html, styles.css, app.js
│   ├── juego/                  # index.html, styles.css, app.js, level.json
│   ├── laboratorio/            # index.html, styles.css, app.js, lessons.json
│   └── ollama/                 # index.html, styles.css, app.js
├── tests/
│   ├── juego.test.cjs          # Pruebas de la simulación Canvas
│   ├── portal.test.cjs          # Pruebas de navegación y demo de cálculo
│   ├── laboratorio.test.cjs     # Pruebas del temario, editor y API
│   ├── ollama.test.cjs          # Pruebas de chat y estado
│   └── check-rust-examples.cjs  # Compila los 39 ejemplos educativos
└── data/                       # SQLite local (ignorado por Git)
```

El flujo de una petición Kanban es: Router → Controller → Service → Repository → SQLite. Los resultados vuelven como JSON. La lógica matemática permanece en `src/calculator.rs`. Los clientes de PokéAPI y de Ollama están en `src/pokemon/` y `src/ollama.rs`: se reutilizan entre escritorio y web, aunque cada proceso mantiene su propio estado.

Los módulos conservan las URL existentes, comandos de ejecución, ejecutables, variables de entorno y el esquema de datos. No necesitas recrear `data/kanban.sqlite3`.

Consulta [la guía de arquitectura](docs/architecture.md) antes de añadir un ejemplo nuevo.

### Pruebas por característica

```powershell
cargo test --no-default-features
cargo test
cargo test --no-default-features --features web
```

La primera orden prueba el motor de cálculo sin dependencias opcionales. Las otras prueban la aplicación de escritorio (navegación y vistas headless, filtros y paginación) y el servidor (incluido el cliente PokéAPI con respuestas simuladas), respectivamente. GitHub Actions también compila ambos ejecutables y verifica las rutas HTTP, Swagger, las operaciones CRUD y la persistencia tras reiniciar el servidor.

Proyecto educativo de **AnderCode**.


