//! Catálogo nativo de Pokémon con paginación, filtros y una vista de detalle.

use eframe::egui::{self, Align, Align2, FontId, Layout, Rect, RichText, Stroke};

use crate::pokemon::{PokemonDetail, PokemonSummary, matches_query};
use super::{pokemon_images::PokemonImages, pokemon_worker::{PokemonClient, Request}, theme::*};

const MAX_COLUMNS: usize = 4;
const MAX_ROWS: usize = 3;
const MIN_CARD_WIDTH: f32 = 204.0;
const CARD_HEIGHT: f32 = 164.0;
const GRID_GAP: f32 = 10.0;
const SCROLL_PAD: f32 = 18.0;
const PAGER_SPACE: f32 = 38.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CatalogLayout {
    columns: usize,
    page_size: usize,
}

impl CatalogLayout {
    fn for_space(width: f32, height: f32) -> Self {
        let columns = (((width + GRID_GAP) / (MIN_CARD_WIDTH + GRID_GAP)).floor() as usize)
            .clamp(1, MAX_COLUMNS);
        let rows = (((height + GRID_GAP) / (CARD_HEIGHT + GRID_GAP)).floor() as usize)
            .clamp(1, MAX_ROWS);
        Self { columns, page_size: columns * rows }
    }

    fn card_width(self, width: f32) -> f32 {
        ((width - GRID_GAP * self.columns.saturating_sub(1) as f32) / self.columns as f32).max(1.0)
    }
}
const TYPES: &[(&str, &str)] = &[
    ("", "Todos los tipos"), ("normal", "Normal"), ("fire", "Fuego"),
    ("water", "Agua"), ("electric", "Eléctrico"), ("grass", "Planta"),
    ("ice", "Hielo"), ("fighting", "Lucha"), ("poison", "Veneno"),
    ("ground", "Tierra"), ("flying", "Volador"), ("psychic", "Psíquico"),
    ("bug", "Bicho"), ("rock", "Roca"), ("ghost", "Fantasma"),
    ("dragon", "Dragón"), ("dark", "Siniestro"), ("steel", "Acero"), ("fairy", "Hada"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Sort {
    #[default]
    Number,
    NumberDescending,
    Name,
    NameDescending,
}

impl Sort {
    fn label(self) -> &'static str {
        match self {
            Self::Number => "Número ascendente",
            Self::NumberDescending => "Número descendente",
            Self::Name => "Nombre A-Z",
            Self::NameDescending => "Nombre Z-A",
        }
    }
}

#[derive(Default)]
pub(super) struct PokemonView {
    list: Request<Vec<PokemonSummary>>,
    detail: Request<PokemonDetail>,
    client: Option<PokemonClient>,
    selected: Option<PokemonSummary>,
    search: String,
    kind: usize,
    sort: Sort,
    page: usize,
    page_size: usize,
    images: PokemonImages,
}

impl PokemonView {
    fn client(&mut self) -> Result<&PokemonClient, String> {
        if self.client.is_none() {
            self.client = Some(PokemonClient::new()?);
        }
        self.client.as_ref().ok_or_else(|| "Cliente HTTP no disponible.".to_owned())
    }

    fn load_list(&mut self, ctx: &egui::Context) {
        let kind = TYPES[self.kind].0.to_owned();
        log::info!("Cargando catálogo: tipo={}", if kind.is_empty() { "todos" } else { &kind });
        self.list = match self.client() {
            Ok(client) => client.list(ctx, kind),
            Err(error) => { log::error!("{error}"); Request::Failed(error) },
        };
        self.page = 0;
    }

    fn load_detail(&mut self, ctx: &egui::Context) {
        if let Some(id) = self.selected.as_ref().map(|pokemon| pokemon.id) {
            log::info!("Cargando detalle #{id}");
            self.detail = match self.client() {
                Ok(client) => client.detail(ctx, id),
                Err(error) => { log::error!("{error}"); Request::Failed(error) },
            };
        }
    }

    pub(super) fn show(&mut self, ctx: &egui::Context) {
        if self.list.is_idle() {
            self.load_list(ctx);
        }
        self.list.poll();
        self.detail.poll();

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(18i8))
            .show(ctx, |ui| {
                if self.selected.is_some() {
                    self.show_detail(ui);
                } else {
                    self.show_catalogue(ui);
                }
            });
    }

    #[cfg(test)]
    pub(super) fn is_not_started(&self) -> bool {
        self.client.is_none() && self.list.is_idle()
    }

    fn show_catalogue(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Pokédex").size(27.0).strong());
                ui.label(RichText::new("Explora los Pokémon del #001 al #150").size(13.0).color(MUTED));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.hyperlink_to("Fuente: PokéAPI", "https://pokeapi.co/");
            });
        });
        ui.add_space(13.0);

        let previous_kind = self.kind;
        let previous_sort = self.sort;
        let mut changed_search = false;
        let mut clear = false;
        let mut reload = false;
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Nombre o número").size(12.0).color(MUTED));
                    changed_search = ui.add(egui::TextEdit::singleline(&mut self.search)
                        .hint_text("Pikachu o 025").desired_width(175.0).char_limit(80)).changed();
                });
                ui.vertical(|ui| {
                    ui.label(RichText::new("Tipo").size(12.0).color(MUTED));
                    egui::ComboBox::from_id_salt("pokemon_type")
                        .selected_text(TYPES[self.kind].1).width(125.0).show_ui(ui, |ui| {
                            for (index, (_, name)) in TYPES.iter().enumerate() {
                                ui.selectable_value(&mut self.kind, index, *name);
                            }
                        });
                });
                ui.vertical(|ui| {
                    ui.label(RichText::new("Orden").size(12.0).color(MUTED));
                    egui::ComboBox::from_id_salt("pokemon_sort")
                        .selected_text(self.sort.label()).width(145.0).show_ui(ui, |ui| {
                            for sort in [Sort::Number, Sort::NumberDescending, Sort::Name, Sort::NameDescending] {
                                ui.selectable_value(&mut self.sort, sort, sort.label());
                            }
                        });
                });
                ui.vertical(|ui| {
                    ui.add_space(16.0);
                    clear = ui.button("Limpiar").clicked();
                });
                ui.vertical(|ui| {
                    ui.add_space(16.0);
                    reload = ui.button("Recargar").on_hover_text("Reintentar catálogo e imágenes visibles").clicked();
                });
            });
        });
        if clear {
            self.search.clear();
            self.kind = 0;
            self.sort = Sort::Number;
            self.page = 0;
            log::debug!("Filtros de catálogo limpiados");
        }
        if changed_search || self.sort != previous_sort {
            self.page = 0;
        }
        if reload {
            log::info!("Reintento manual del catálogo");
            // Liberar las miniaturas de la página actual permite reintentar imágenes fallidas.
            if let Request::Ready(items) = &self.list {
                let filtered = filtered_items(items, &self.search, self.sort);
                for pokemon in visible_page(&filtered, self.page, self.page_size.max(1)) {
                    self.images.retry(ui.ctx(), &sprite_url(pokemon.id));
                }
            }
        }
        if self.kind != previous_kind || reload {
            let old_page = self.page;
            self.load_list(ui.ctx());
            if self.kind == previous_kind && !clear { self.page = old_page; }
        }
        ui.add_space(12.0);

        let filtered = match &self.list {
            Request::Ready(items) => filtered_items(items, &self.search, self.sort),
            Request::Failed(message) => {
                if show_error(ui, message) {
                    self.load_list(ui.ctx());
                }
                return;
            }
            Request::Idle | Request::Loading(_) => {
                show_loading(ui, "Consultando PokéAPI...");
                return;
            }
        };

        if filtered.is_empty() {
            ui.label(RichText::new("0 de 150 Pokémon").color(MUTED));
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No encontramos Pokémon con esos filtros.").size(16.0).strong());
                ui.label(RichText::new("Prueba otro nombre, número o tipo.").color(MUTED));
            });
            return;
        }

        // El alto disponible después de filtros decide cuántas filas caben.
        // Al cambiar el tamaño, mantenemos visible el primer Pokémon de la página anterior.
        let layout = CatalogLayout::for_space(
            (ui.available_width() - SCROLL_PAD).max(1.0),
            (ui.available_height() - PAGER_SPACE).max(1.0),
        );
        if self.page_size != layout.page_size {
            let anchor = self.page.saturating_mul(self.page_size);
            self.page_size = layout.page_size;
            self.page = anchor / self.page_size;
            log::debug!("Cuadrícula adaptada: {} columnas, {} Pokémon por página", layout.columns, layout.page_size);
        }
        let pages = page_count(filtered.len(), self.page_size);
        self.page = self.page.min(pages - 1);
        let old_page = self.page;
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} de 150 Pokémon", filtered.len())).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(self.page + 1 < pages, egui::Button::new("Siguiente")).clicked() {
                    self.page += 1;
                }
                ui.label(format!("Página {} de {}", self.page + 1, pages));
                if ui.add_enabled(self.page > 0, egui::Button::new("Anterior")).clicked() {
                    self.page -= 1;
                }
            });
        });
        if old_page != self.page {
            log::debug!("Página {} de {pages}", self.page + 1);
        }
        ui.add_space(8.0);
        let page = visible_page(&filtered, self.page, self.page_size);
        let rendered = egui::ScrollArea::vertical()
            .id_salt(("pokemon_page", self.kind, self.page, self.page_size))
            .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .auto_shrink([false, false]).show(ui, |ui| {
                render_grid(ui, page, layout, &mut self.images)
            }).inner;
        let selected = rendered.selected;
        if let Some(pokemon) = selected {
            self.selected = Some(pokemon);
            self.load_detail(ui.ctx());
        }
    }

    fn show_detail(&mut self, ui: &mut egui::Ui) {
        if ui.button("Volver al catálogo").clicked() {
            log::debug!("Volviendo al catálogo");
            self.selected = None;
            self.detail = Request::Idle;
            return;
        }
        let Some(pokemon) = &self.selected else { return; };
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("#{:03}", pokemon.id)).size(17.0).color(ACCENT).strong());
            ui.label(RichText::new(display_name(&pokemon.name)).size(30.0).strong());
        });
        ui.add_space(14.0);
        match &self.detail {
            Request::Ready(detail) => {
                egui::ScrollArea::vertical().id_salt("pokemon_detail")
                    .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .auto_shrink([false, false]).show(ui, |ui| {
                    if ui.available_width() >= 640.0 {
                        ui.columns(2, |columns| {
                            show_characteristics(&mut columns[0], detail, &mut self.images);
                            show_stats(&mut columns[1], detail);
                        });
                    } else {
                        show_characteristics(ui, detail, &mut self.images);
                        ui.add_space(10.0);
                        show_stats(ui, detail);
                    }
                });
            }
            Request::Failed(message) => {
                if show_error(ui, message) {
                    self.load_detail(ui.ctx());
                }
            }
            Request::Idle | Request::Loading(_) => show_loading(ui, "Cargando ficha..."),
        }
    }
}

fn filtered_items(items: &[PokemonSummary], query: &str, sort: Sort) -> Vec<PokemonSummary> {
    let mut result: Vec<_> = items.iter().filter(|pokemon| matches_query(pokemon, query)).cloned().collect();
    match sort {
        Sort::Number => result.sort_by_key(|pokemon| pokemon.id),
        Sort::NumberDescending => result.sort_by_key(|pokemon| std::cmp::Reverse(pokemon.id)),
        Sort::Name => result.sort_by(|a, b| a.name.cmp(&b.name)),
        Sort::NameDescending => result.sort_by(|a, b| b.name.cmp(&a.name)),
    }
    result
}

fn page_count(count: usize, page_size: usize) -> usize {
    count.div_ceil(page_size.max(1)).max(1)
}

fn visible_page(items: &[PokemonSummary], page: usize, page_size: usize) -> &[PokemonSummary] {
    let page_size = page_size.max(1);
    let start = page.saturating_mul(page_size).min(items.len());
    &items[start..start.saturating_add(page_size).min(items.len())]
}

fn display_name(name: &str) -> String {
    name.split('-').map(|word| {
        let mut chars = word.chars();
        chars.next().map_or_else(String::new, |first| format!("{}{}", first.to_uppercase(), chars.as_str()))
    }).collect::<Vec<_>>().join(" ")
}

fn sprite_url(id: u16) -> String {
    format!("https://raw.githubusercontent.com/PokeAPI/sprites/master/sprites/pokemon/{id}.png")
}

struct RenderedGrid {
    selected: Option<PokemonSummary>,
    #[cfg(test)]
    rects: Vec<Rect>,
}

fn render_grid(
    ui: &mut egui::Ui, items: &[PokemonSummary], layout: CatalogLayout, images: &mut PokemonImages,
) -> RenderedGrid {
    let mut rendered = RenderedGrid {
        selected: None,
        #[cfg(test)]
        rects: Vec::new(),
    };
    // Se mide dentro del ScrollArea, no se usa el ancho original de la ventana.
    let width = layout.card_width((ui.available_width() - SCROLL_PAD).max(1.0));
    ui.spacing_mut().item_spacing.y = GRID_GAP;
    for row in items.chunks(layout.columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GRID_GAP;
            for pokemon in row {
                let (rect, clicked) = ui.push_id(pokemon.id, |ui| {
                    pokemon_card(ui, pokemon, width, images)
                }).inner;
                if clicked { rendered.selected = Some(pokemon.clone()); }
                #[cfg(test)]
                rendered.rects.push(rect);
                #[cfg(not(test))]
                let _ = rect;
            }
        });
    }
    rendered
}

fn pokemon_card(ui: &mut egui::Ui, pokemon: &PokemonSummary, width: f32, images: &mut PokemonImages) -> (Rect, bool) {
    // El contenido se pinta dentro de un rectángulo reservado de tamaño fijo.
    // Ningún nombre, imagen o botón puede aumentar el ancho de la columna.
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, CARD_HEIGHT), egui::Sense::click());
    let painter = ui.painter_at(rect);
    let highlighted = response.hovered() || response.has_focus();
    painter.rect_filled(rect, 12u8, PANEL);
    painter.rect_stroke(rect, 12u8, Stroke::new(1.0_f32, if highlighted { ACCENT } else { BORDER }), egui::StrokeKind::Inside);
    painter.text(rect.left_top() + egui::vec2(10.0, 9.0), Align2::LEFT_TOP,
        format!("#{:03}", pokemon.id), FontId::proportional(12.0), MUTED);

    let art = Rect::from_min_max(rect.left_top() + egui::vec2(8.0, 25.0),
        rect.right_top() + egui::vec2(-8.0, 108.0));
    painter.rect_filled(art, 8u8, SURFACE);
    images.paint(ui, &sprite_url(pokemon.id), art.shrink(1.0));
    painter.text(egui::pos2(rect.center().x, rect.top() + 119.0), Align2::CENTER_CENTER,
        display_name(&pokemon.name), FontId::proportional(15.0), TEXT);

    let button_rect = Rect::from_min_max(rect.left_bottom() + egui::vec2(8.0, -34.0),
        rect.right_bottom() + egui::vec2(-8.0, -7.0));
    painter.rect_filled(button_rect, 6u8, SURFACE);
    painter.text(button_rect.center(), Align2::CENTER_CENTER, "Ver detalle",
        FontId::proportional(13.0), ACCENT);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true,
        format!("Ver detalle de {}", display_name(&pokemon.name))));
    (rect, response.clicked())
}

fn type_label(kind: &str) -> &str {
    TYPES.iter().find(|(value, _)| *value == kind).map_or(kind, |(_, name)| *name)
}

fn show_characteristics(ui: &mut egui::Ui, detail: &PokemonDetail, images: &mut PokemonImages) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            let size = ui.available_width().min(225.0).max(1.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
            images.paint(ui, &detail.image, rect);
            if ui.small_button("Recargar imagen").clicked() {
                images.retry(ui.ctx(), &detail.image);
            }
        });
        ui.add_space(7.0);
        ui.horizontal_wrapped(|ui| {
            for kind in &detail.types {
                egui::Frame::new().fill(SURFACE).corner_radius(7u8).inner_margin(7i8)
                    .show(ui, |ui| { ui.label(RichText::new(type_label(kind)).strong().color(ACCENT)); });
            }
        });
        ui.add_space(9.0);
        egui::Grid::new("pokemon_metrics").num_columns(2).spacing([18.0, 8.0]).show(ui, |ui| {
            metric(ui, "Altura", format!("{:.1} m", detail.height_m));
            metric(ui, "Peso", format!("{:.1} kg", detail.weight_kg));
            ui.end_row();
            metric(ui, "Experiencia base", detail.base_experience.map_or("N/D".to_owned(), |value| value.to_string()));
            let total: u32 = detail.stats.iter().map(|stat| u32::from(stat.base_stat)).sum();
            metric(ui, "Total estadísticas", total.to_string());
            ui.end_row();
        });
        ui.add_space(8.0);
        ui.label(RichText::new("Imágenes: repositorio de sprites de PokéAPI.").size(10.0).color(MUTED));
    });
}

fn metric(ui: &mut egui::Ui, label: &str, value: String) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(11.0).color(MUTED));
        ui.label(RichText::new(value).size(17.0).strong());
    });
}

fn stat_label(name: &str) -> &str {
    match name {
        "hp" => "PS",
        "attack" => "Ataque",
        "defense" => "Defensa",
        "special-attack" => "Ataque especial",
        "special-defense" => "Defensa especial",
        "speed" => "Velocidad",
        _ => name,
    }
}

fn show_stats(ui: &mut egui::Ui, detail: &PokemonDetail) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Estadísticas base").size(19.0).strong());
        ui.add_space(8.0);
        for stat in &detail.stats {
            ui.horizontal(|ui| {
                ui.label(stat_label(&stat.name));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(stat.base_stat.to_string()).strong());
                });
            });
            let ratio = (f32::from(stat.base_stat) / 255.0).clamp(0.0, 1.0);
            ui.add(egui::ProgressBar::new(ratio).fill(ACCENT).desired_height(8.0));
            ui.add_space(7.0);
        }
        ui.separator();
        ui.add_space(8.0);
        ui.label(RichText::new("Habilidades").size(19.0).strong());
        for ability in &detail.abilities {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(display_name(&ability.name)).strong());
                if ability.is_hidden { ui.label(RichText::new("Oculta").size(11.0).color(MUTED)); }
            });
        }
    });
}

fn show_loading(ui: &mut egui::Ui, message: &str) {
    ui.add_space(26.0);
    ui.vertical_centered(|ui| {
        ui.spinner();
        ui.label(RichText::new(message).color(MUTED));
    });
}

fn show_error(ui: &mut egui::Ui, message: &str) -> bool {
    ui.add_space(20.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(message).color(DANGER));
        ui.add_space(7.0);
        ui.button("Reintentar").clicked()
    }).inner
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u16, name: &str) -> PokemonSummary {
        PokemonSummary { id, name: name.into(), image: format!("https://example.invalid/{id}.png") }
    }

    #[test]
    fn filters_sorts_and_paginates() {
        let fixtures = vec![item(25, "pikachu"), item(1, "bulbasaur"), item(150, "mewtwo")];
        assert_eq!(filtered_items(&fixtures, "025", Sort::Number)[0].id, 25);
        assert_eq!(filtered_items(&fixtures, "MEW", Sort::Number)[0].id, 150);
        assert_eq!(filtered_items(&fixtures, "", Sort::NumberDescending)[0].id, 150);
        assert_eq!(filtered_items(&fixtures, "", Sort::Name)[0].id, 1);
        assert_eq!(filtered_items(&fixtures, "", Sort::NameDescending)[0].id, 25);
        let full: Vec<_> = (1..=150).map(|id| item(id, "pokemon")).collect();
        assert_eq!(page_count(full.len(), 12), 13);
        assert_eq!(visible_page(&full, 0, 12).len(), 12);
        assert_eq!(visible_page(&full, 12, 12).len(), 6);
        assert_eq!(visible_page(&full, 12, 12)[5].id, 150);
        assert!(visible_page(&full, 500, 12).is_empty());
    }

    #[test]
    fn catalogue_layout_adapts_to_width_and_height() {
        assert_eq!(CatalogLayout::for_space(1020.0, 520.0), CatalogLayout { columns: 4, page_size: 12 });
        assert_eq!(CatalogLayout::for_space(1020.0, 340.0), CatalogLayout { columns: 4, page_size: 8 });
        assert_eq!(CatalogLayout::for_space(710.0, 340.0), CatalogLayout { columns: 3, page_size: 6 });
        assert_eq!(CatalogLayout::for_space(400.0, 100.0), CatalogLayout { columns: 1, page_size: 1 });
        assert_eq!(page_count(150, 6), 25);
        assert_eq!(page_count(150, 8), 19);
    }

    #[test]
    fn grid_cards_fit_panel_at_different_window_sizes() {
        let fixtures: Vec<_> = (1..=12).map(|id| item(id, "pokemon")).collect();
        for (width, height) in [(780.0, 560.0), (1070.0, 720.0), (1280.0, 900.0), (880.0, 500.0)] {
            let ctx = egui::Context::default();
            let mut images = PokemonImages::default();
            let _ = ctx.run(egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))),
                ..Default::default()
            }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let bounds = ui.available_rect_before_wrap();
                    let layout = CatalogLayout::for_space(
                        bounds.width() - SCROLL_PAD, bounds.height() - PAGER_SPACE,
                    );
                    let actual = render_grid(ui, &fixtures[..layout.page_size], layout, &mut images);
                    assert_eq!(actual.rects.len(), layout.page_size);
                    for rect in &actual.rects {
                        assert!(rect.right() <= bounds.right() + 0.5, "{rect:?} exceeds {bounds:?}");
                        assert!(rect.bottom() <= bounds.bottom() + 0.5, "{rect:?} exceeds {bounds:?}");
                    }
                    for row in actual.rects.chunks(layout.columns) {
                        for adjacent in row.windows(2) {
                            assert!(adjacent[0].right() <= adjacent[1].left());
                        }
                    }
                });
            });
        }
    }

    #[test]
    fn renders_catalogue_and_detail_without_network() {
        let ctx = egui::Context::default();
        let summary = item(25, "pikachu");
        let mut view = PokemonView { list: Request::Ready(vec![summary.clone()]), ..Default::default() };
        let _ = ctx.run(egui::RawInput::default(), |ctx| view.show(ctx));
        view.selected = Some(summary.clone());
        view.detail = Request::Ready(PokemonDetail {
            id: 25, name: summary.name, image: summary.image, types: vec!["electric".into()],
            height_m: 0.4, weight_kg: 6.0, base_experience: Some(112), abilities: vec![], stats: vec![],
        });
        let _ = ctx.run(egui::RawInput::default(), |ctx| view.show(ctx));
        assert!(view.client.is_none());
    }
}
