# AnderCode — Rust 🦀

Dos aplicaciones sobre el proyecto original `hola_rust`: una calculadora de escritorio con egui/eframe y una web de presentación de AnderCode con Axum/Tokio. Ambas reutilizan el motor de cálculo en Rust. La aplicación de escritorio no requiere tecnologías web.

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
│   └── bin/
│       └── andercode_web.rs    # Servidor Axum, rutas y API
└── web/
    ├── index.html              # Presentación
    ├── styles.css              # Diseño adaptable
    └── app.js                  # Eventos y peticiones HTTP
```

`eframe` abre y administra la ventana y `egui` dibuja sus componentes. La estructura `Calculator` centraliza el estado y la lógica para que el programa sea fácil de estudiar y ampliar.

Proyecto educativo de **AnderCode**.
