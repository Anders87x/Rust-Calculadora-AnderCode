# AnderCode — Rust 🦀

Aplicaciones sobre el proyecto original `hola_rust`: una calculadora de escritorio con egui/eframe y una web de presentación de AnderCode con Axum/Tokio. La calculadora de escritorio y su demo web reutilizan el motor de cálculo en Rust. El portal incluye además un Kanban con SQLite. La aplicación de escritorio no requiere tecnologías web.

## Aplicación de escritorio

- Suma, resta, multiplicación y división.
- Números decimales, cambio de signo y porcentaje simple (x / 100).
- C para limpiar la operación y DEL para borrar el último carácter.
- Operaciones encadenadas de izquierda a derecha, como en una calculadora básica.
- Historial de las últimas 50 operaciones de la sesión; pulsa un resultado para recuperarlo.
- Botones y teclado físico, copia del resultado y control de la división entre cero.
- Ventana de Windows independiente; la compilación release no muestra la consola.

El cálculo utiliza `f64` con redondeo de presentación. No es una calculadora financiera ni científica de precisión arbitraria. El historial no se guarda al cerrar la aplicación.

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

## Documentación OpenAPI + Swagger UI

La documentación se genera en Rust mediante `utoipa` y se visualiza con Swagger UI. Desde el portal principal y el tablero Kanban encontrarás el enlace **Swagger API**.

- Interfaz: [http://127.0.0.1:3000/swagger-ui/](http://127.0.0.1:3000/swagger-ui/)
- Acceso corto: [http://127.0.0.1:3000/swagger](http://127.0.0.1:3000/swagger)
- Especificación OpenAPI JSON: [http://127.0.0.1:3000/api-docs/openapi.json](http://127.0.0.1:3000/api-docs/openapi.json)

Incluye las cinco operaciones de Kanban, la API de la calculadora y la información del proyecto. Selecciona un método, pulsa **Try it out**, introduce los parámetros o el JSON y pulsa **Execute**. Las operaciones de escritura de Kanban modifican la base de datos real, así que utiliza tareas de prueba.

La documentación se declara junto a cada handler mediante `#[utoipa::path(...)]` y los modelos mediante `#[derive(ToSchema)]`. Al añadir o modificar un endpoint, actualiza sus atributos y recompila el servidor. Swagger UI se incluye mediante la característica `vendored` de `utoipa-swagger-ui`, evitando la descarga de sus recursos desde una CDN durante la ejecución.

Para comprobar la documentación en las pruebas:

```powershell
cargo test --no-default-features --features web
```

## Organización del proyecto

```text
hola_rust/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── src/
│   ├── main.rs                 # Ventana gráfica de escritorio
│   ├── lib.rs                  # Biblioteca compartida
│   ├── calculator.rs           # Estado, operaciones y pruebas unitarias
│   ├── kanban.rs                # Persistencia SQLite y API Kanban
│   └── bin/
│       └── andercode_web.rs    # Servidor Axum, rutas y API
└── web/
    ├── index.html              # Presentación
    ├── styles.css              # Diseño adaptable
    ├── app.js                  # Eventos y peticiones HTTP
    ├── kanban.html             # Tablero Kanban
    ├── kanban.css              # Estilos del tablero
    └── kanban.js               # CRUD y drag & drop
```

`eframe` abre y administra la ventana y `egui` dibuja sus componentes. La estructura `Calculator` centraliza el estado y la lógica para que el programa sea fácil de estudiar y ampliar.

Proyecto educativo de **AnderCode**.
