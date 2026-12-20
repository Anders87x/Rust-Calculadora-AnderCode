//! Catálogo nativo de Pokémon con paginación, filtros y una vista de detalle.

use eframe::egui::{self, Align, Layout, RichText};

use crate::pokemon::{PokemonDetail, PokemonSummary, matches_query};
use super::{pokemon_worker::{PokemonClient, Request}, theme::*};

const PAGE_SIZE: usize = 12;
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
            Self::Name => "Nombre A–Z",
            Self::NameDescending => "Nombre Z–A",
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
        self.list = match self.client() {
            Ok(client) => client.list(ctx, kind),
            Err(error) => Request::Failed(error),
        };
        self.page = 0;
    }

    fn load_detail(&mut self, ctx: &egui::Context) {
        if let Some(id) = self.selected.as_ref().map(|pokemon| pokemon.id) {
            self.detail = match self.client() {
                Ok(client) => client.detail(ctx, id),
                Err(error) => Request::Failed(error),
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
        }
        if changed_search || self.sort != previous_sort {
            self.page = 0;
        }
        if reload {
            // Liberar las miniaturas de la página actual permite reintentar imágenes fallidas.
            if let Request::Ready(items) = &self.list {
                let filtered = filtered_items(items, &self.search, self.sort);
                for pokemon in visible_page(&filtered, self.page) {
                    ui.ctx().forget_image(&sprite_url(pokemon.id));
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
                show_loading(ui, "Consultando PokéAPI…");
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

        let pages = page_count(filtered.len());
        self.page = self.page.min(pages - 1);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} de 150 Pokémon", filtered.len())).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(self.page + 1 < pages, egui::Button::new("Siguiente →")).clicked() {
                    self.page += 1;
                }
                ui.label(format!("Página {} de {}", self.page + 1, pages));
                if ui.add_enabled(self.page > 0, egui::Button::new("← Anterior")).clicked() {
                    self.page -= 1;
                }
            });
        });
        ui.add_space(8.0);
        let mut selected = None;
        let page = visible_page(&filtered, self.page);
        let columns = if ui.available_width() >= 950.0 { 4 } else { 3 };
        let width = ((ui.available_width() - (columns as f32 - 1.0) * 10.0) / columns as f32 - 25.0).max(100.0);
        egui::ScrollArea::vertical().id_salt(("pokemon_page", self.kind, self.page))
            .auto_shrink([false, false]).show(ui, |ui| {
                egui::Grid::new("pokemon_grid").num_columns(columns).spacing([10.0, 10.0]).show(ui, |ui| {
                    for row in page.chunks(columns) {
                        for pokemon in row {
                            ui.push_id(pokemon.id, |ui| {
                                if pokemon_card(ui, pokemon, width) {
                                    selected = Some(pokemon.clone());
                                }
                            });
                        }
                        ui.end_row();
                    }
                });
            });
        if let Some(pokemon) = selected {
            self.selected = Some(pokemon);
            self.load_detail(ui.ctx());
        }
    }

    fn show_detail(&mut self, ui: &mut egui::Ui) {
        if ui.button("← Volver al catálogo").clicked() {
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
                egui::ScrollArea::vertical().id_salt("pokemon_detail").auto_shrink([false, false]).show(ui, |ui| {
                    ui.columns(2, |columns| {
                        show_characteristics(&mut columns[0], detail);
                        show_stats(&mut columns[1], detail);
                    });
                });
            }
            Request::Failed(message) => {
                if show_error(ui, message) {
                    self.load_detail(ui.ctx());
                }
            }
            Request::Idle | Request::Loading(_) => show_loading(ui, "Cargando ficha…"),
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

fn page_count(count: usize) -> usize {
    count.div_ceil(PAGE_SIZE).max(1)
}

fn visible_page(items: &[PokemonSummary], page: usize) -> &[PokemonSummary] {
    let start = page.saturating_mul(PAGE_SIZE).min(items.len());
    &items[start..(start + PAGE_SIZE).min(items.len())]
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

fn pokemon_card(ui: &mut egui::Ui, pokemon: &PokemonSummary, width: f32) -> bool {
    card().show(ui, |ui| {
        ui.set_width(width);
        ui.label(RichText::new(format!("#{:03}", pokemon.id)).size(11.0).color(MUTED).strong());
        ui.vertical_centered(|ui| {
            egui::Frame::new().fill(SURFACE).corner_radius(9u8).inner_margin(3i8).show(ui, |ui| {
                ui.add(egui::Image::new(sprite_url(pokemon.id))
                    .fit_to_exact_size(egui::vec2(92.0, 92.0)).show_loading_spinner(true));
            });
            ui.add_space(5.0);
            ui.label(RichText::new(display_name(&pokemon.name)).size(16.0).strong());
            ui.add_space(6.0);
            ui.add_sized([width, 27.0], egui::Button::new(RichText::new("Ver detalle →").color(ACCENT))).clicked()
        }).inner
    }).inner
}

fn type_label(kind: &str) -> &str {
    TYPES.iter().find(|(value, _)| *value == kind).map_or(kind, |(_, name)| *name)
}

fn show_characteristics(ui: &mut egui::Ui, detail: &PokemonDetail) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add(egui::Image::new(detail.image.clone())
                .fit_to_exact_size(egui::vec2(225.0, 225.0)).show_loading_spinner(true));
            if ui.small_button("Recargar imagen").clicked() {
                ui.ctx().forget_image(&detail.image);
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
            metric(ui, "Experiencia base", detail.base_experience.map_or("—".to_owned(), |value| value.to_string()));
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
        assert_eq!(page_count(full.len()), 13);
        assert_eq!(visible_page(&full, 0).len(), 12);
        assert_eq!(visible_page(&full, 12).len(), 6);
        assert_eq!(visible_page(&full, 12)[5].id, 150);
        assert!(visible_page(&full, 500).is_empty());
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
