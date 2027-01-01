use super::*;
use crate::history::History;

pub fn show(ui: &mut Ui, lang: Language, history: &mut History) {
    title(ui, lang.pick("Riwayat campuran", "Blend history"), lang.pick(
        "Hasil tersimpan otomatis di komputer ini. Melihat riwayat tidak mengubah proyek aktif.",
        "Results are saved on this computer. Viewing history leaves the current project unchanged.",
    ));
    if let Some(error) = &history.error {
        ui.label(format!(
            "⚠  {} {error}",
            lang.pick("Gagal membaca riwayat.", "Could not read history.")
        ));
        return;
    }
    if history.entries.is_empty() {
        ui.label(lang.pick(
            "Belum ada riwayat. Hitung campuran di halaman Target untuk menyimpan hasil pertama.",
            "No history yet. Calculate a blend on the Target page to save your first result.",
        ));
        return;
    }
    if history.pages() > 1 {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    history.page > 0,
                    Button::new(lang.pick("Lebih baru", "Newer")),
                )
                .clicked()
            {
                history.open_page(history.page - 1);
            }
            ui.label(format!("{} / {}", history.page + 1, history.pages()));
            if ui
                .add_enabled(
                    history.page + 1 < history.pages(),
                    Button::new(lang.pick("Lebih lama", "Older")),
                )
                .clicked()
            {
                history.open_page(history.page + 1);
            }
        });
    }
    for (i, entry) in history.entries.iter_mut().enumerate() {
        let Some(entry) = entry else {
            ui.label(lang.pick(
                "⚠  Satu catatan rusak atau tidak dapat dibaca.",
                "⚠  One record is damaged or unreadable.",
            ));
            continue;
        };
        let out = &entry.output;
        let status = match &out.trips {
            Some(Ok(p)) if p.passed && !out.target.accepts(p) => {
                lang.pick("⚠  Tonase gagal", "⚠  Outside tolerance")
            }
            Some(Ok(p)) if p.optimized && p.passed => {
                lang.pick("✓  Rit optimal", "✓  Optimal trips")
            }
            Some(Ok(p)) if p.passed => {
                lang.pick("✓  Lolos setelah rit", "✓  Passed after rounding")
            }
            Some(Ok(_)) => lang.pick("⚠  Gagal setelah rit", "⚠  Failed after rounding"),
            Some(Err(_)) => lang.pick("⚠  Rit tidak tersedia", "⚠  Trips unavailable"),
            None => lang.pick("✓  Optimasi lolos", "✓  Optimization passed"),
        };
        ui.push_id((history.page, i, &entry.date), |ui| {
            card(ui).inner_margin(14).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(245.);
                        ui.label(bold(&entry.date, 15.));
                        ui.add(Label::new(RichText::new(&entry.source).weak()).truncate())
                            .on_hover_text(&entry.source);
                    });
                    let mode = if out.maximum {
                        lang.pick("Maksimum", "Maximum")
                    } else {
                        "Target"
                    };
                    ui.label(format!(
                        "{mode}  {:.2} {}",
                        out.target.tonnes,
                        out.target.basis.unit()
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = if entry.expanded {
                            lang.pick("Tutup", "Close")
                        } else {
                            lang.pick("Detail", "Details")
                        };
                        if ui.add_sized([86., 34.], Button::new(label)).clicked() {
                            entry.expanded = !entry.expanded;
                        }
                        ui.label(bold(status, 14.));
                    });
                });
            });
            if entry.expanded {
                if let Some(c) = out.capacity {
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{}  {c:.2} t",
                            lang.pick("Kapasitas truk", "Truck capacity")
                        ));
                        ui.selectable_value(
                            &mut entry.show_trips,
                            false,
                            lang.pick("Optimasi", "Optimization"),
                        );
                        ui.selectable_value(
                            &mut entry.show_trips,
                            true,
                            lang.pick("Daftar muat", "Loading plan"),
                        );
                    });
                }
                result::details(ui, lang, &entry.piles, out, entry.show_trips);
                ui.add_space(12.);
            }
        });
    }
}
