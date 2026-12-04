use super::*;
use egui::{self, pos2, vec2, Rect};
use peninsula_contracts::ExtensionId;
use peninsula_ui::assets::icons::Icons;
use peninsula_ui::renderer;

#[test]
fn market_header_is_capsule_and_prices_are_centered_under_their_headers() {
    let mut market = MarketExtension::new();
    market.watchlist.assets.truncate(1);
    market.last_updated = Some("09:14:48".into());
    let asset = market.watchlist.assets[0].clone();
    let mut quote = MarketQuote::loading(asset.clone());
    quote.name = "Apple Inc.".into();
    quote.price = Some(349.21);
    quote.change_percent = Some(-0.92);
    market.quotes.insert(asset.cache_key(), quote);
    for width in [430.0, 780.0] {
        let ctx = egui::Context::default();
        let icons = Icons::load(&ctx);
        let view = build(&market);
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                renderer::show_widget(
                    ui,
                    Rect::from_min_size(pos2(20.0, 20.0), vec2(width, 400.0)),
                    &ExtensionId::builtin("builtin.market/overview"),
                    &view,
                    &icons,
                    1.0,
                );
            });
        });
        let text_bounds = |value: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == value => {
                        Some(text.galley.rect.translate(text.pos.to_vec2()))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {value}"))
        };
        assert!(text_bounds("更新于 09:14:48").right() < text_bounds("刷新").left());
        assert!((text_bounds("AAPL").left() - text_bounds("Apple Inc.").left()).abs() < 1.0);
        assert!(text_bounds("AAPL").left() < text_bounds("资产").left() + 40.0);

        assert!((text_bounds("最新价").center().x - text_bounds("$349.21").center().x).abs() < 1.0);
        assert!((text_bounds("24 小时").center().x - text_bounds("-0.92%").center().x).abs() < 1.0);
        assert!(!output.shapes.iter().any(|shape| match &shape.shape {
            egui::Shape::Text(text) =>
                text.galley.job.text == "×"
                    || text.galley.job.text.contains("项自选")
                    || text.galley.job.text.contains("最新报价"),
            _ => false,
        }));
    }
}
