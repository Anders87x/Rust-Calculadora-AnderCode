# Calculadora AnderCode — Rust 🦀

Calculadora de escritorio desarrollada sobre el proyecto original `hola_rust` con Rust, egui y eframe. La interfaz gráfica se crea directamente desde Rust, sin Electron, HTML, CSS ni JavaScript.

## Funcionalidades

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

## Organización del proyecto

```text
hola_rust/
├── Cargo.toml
├── Cargo.lock
├── README.md
└── src/
    ├── main.rs        # Ventana, estilos, botones, historial y eventos
    └── calculator.rs  # Estado, operaciones y pruebas unitarias
```

`eframe` abre y administra la ventana y `egui` dibuja sus componentes. La estructura `Calculator` centraliza el estado y la lógica para que el programa sea fácil de estudiar y ampliar.

Proyecto educativo de **AnderCode**.
