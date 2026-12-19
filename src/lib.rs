//! Componentes compartidos por el escritorio y el servidor web.

pub mod calculator;

#[cfg(feature = "web")]
pub mod kanban;
