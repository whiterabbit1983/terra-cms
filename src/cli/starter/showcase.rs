//! Editable Operator examples. No accounts, secrets or production data in the seed.
use super::*;

pub(super) fn site(
    kind: &str,
    lang: &str,
    title: Option<&str>,
    policies: &mut project::Files,
) -> V {
    let pick = |en: &'static str, ru: &'static str| if lang == "ru" { ru } else { en };
    let (name, intro, action, rows) = match kind {
        "shop" => {
            let items = [
                ("tea", pick("Meadow tea", "Луговой чай"), 45000, 12),
                ("honey", pick("Forest honey", "Лесной мёд"), 69000, 8),
                ("cup", pick("Clay cup", "Глиняная чашка"), 98000, 0)
            ].map(|(sku,title,price_minor,initial_stock)|json!({ "sku":sku,"title":title,"price_minor":price_minor,"initial_stock":initial_stock }));
            policies.insert(
                "inventory.json".into(),
                project::dump(&json!({"currency":"RUB","items":items})),
            );
            (
                pick("The tea room", "Чайная лавка"),
                pick(
                    "Loose leaf tea, local honey and handmade pottery. Choose your favourites and order for pickup.",
                    "Листовой чай, местный мёд и керамика ручной работы. Выберите товары и оформите заказ с самовывозом.",
                ),
                format!(
                    r#"<a class="action" href="/shop">{}</a>"#,
                    pick("Browse the shop", "Открыть витрину")
                ),
                [
                    (
                        "pickup",
                        pick("Pickup", "Самовывоз"),
                        pick(
                            "Pickup is open Saturday from 10:00 to 16:00. Wait for confirmation before visiting.",
                            "Пункт выдачи открыт в субботу с 10:00 до 16:00. Дождитесь подтверждения заказа перед поездкой.",
                        ),
                    ),
                    (
                        "orders",
                        pick("How to order", "Как заказать"),
                        pick(
                            "Add tea or honey to your cart. Enter a contact and send the order. No online payment is taken.",
                            "Добавьте чай или мёд в корзину, оставьте контакт и отправьте заказ. Онлайн-оплата не требуется.",
                        ),
                    ),
                ],
            )
        }
        "portal" => {
            let model = json!({"fields":{"title":{"kind":"text","required":true},"summary":{"kind":"text"},"internal":{"kind":"text"}},"view":[{"field":"title","tag":"h3"},{"field":"summary","tag":"p"}]});
            policies.insert(
                "runtime.json".into(),
                project::dump(&json!({"models":{"news":model}})),
            );
            (
                pick("Neighbourhood journal", "Районный журнал"),
                pick(
                    "News and walks from the banks of the river.",
                    "Новости и прогулки по набережным нашего города.",
                ),
                format!(
                    "<h2>{}</h2>[[Records? &model=`news`]]",
                    pick("Latest news", "Последние новости")
                ),
                [
                    (
                        "walks",
                        pick("Walks", "Маршруты"),
                        pick(
                            "Start at the old bridge. Follow the north bank to the library, then return through the park.",
                            "Начните у старого моста. Идите по северному берегу до библиотеки и возвращайтесь через парк.",
                        ),
                    ),
                    (
                        "calendar",
                        pick("Calendar", "Афиша"),
                        pick(
                            "Saturday, 11:00 — sketching by the river. Meet at the library steps. Bring pencils and a sketchbook.",
                            "Суббота, 11:00 — рисуем у реки. Встречаемся на ступенях библиотеки. Возьмите карандаши и альбом.",
                        ),
                    ),
                ],
            )
        }
        "members" => {
            policies.insert(
                "accounts.json".into(),
                project::dump(&json!({"registration":"invite"})),
            );
            policies.insert(
                "runtime.json".into(),
                project::dump(&json!({"uploads":true,"gallery":true})),
            );
            (
                pick("Photo club", "Фотоклуб"),
                pick(
                    "Join by invitation to share pictures and discuss our next outing.",
                    "Вступайте по приглашению, делитесь снимками и обсуждайте следующую встречу.",
                ),
                format!(
                    r#"<a class="action" href="/account">{}</a><h2>{}</h2>[[Gallery]][[Comments]]"#,
                    pick("My account", "Личный кабинет"),
                    pick("Club gallery", "Галерея клуба")
                ),
                [
                    (
                        "meetings",
                        pick("Meetings", "Встречи"),
                        pick(
                            "Our Sunday photo walk starts at the station clock at 09:00.",
                            "Воскресная фотопрогулка начинается в 09:00 у вокзальных часов.",
                        ),
                    ),
                    (
                        "rules",
                        pick("Rules", "Правила"),
                        pick(
                            "Share your own pictures only. Images and comments are reviewed before publication. Private files stay separate.",
                            "Загружайте только свои снимки. Фотографии и комментарии проходят модерацию. Личные файлы хранятся отдельно.",
                        ),
                    ),
                ],
            )
        }
        _ => unreachable!(),
    };
    let mut site = components::site("blog", lang, title.unwrap_or(name));
    site["pages"][0]["content"] = json!(intro);
    site["pages"][0]["template"] = json!("Home");
    for (i, (slug, label, body)) in rows.into_iter().enumerate() {
        let page = &mut site["pages"][i + 1];
        page["slug"] = json!(slug);
        page["title"] = json!(label);
        page["content"] = json!(body);
    }
    site["templates"]["Home"] = json!(
        site["templates"]["Base"]
            .as_str()
            .unwrap()
            .replace("</main>", &format!("{action}</main>"))
    );
    site["chunks"]["Layout"] = json!(format!(
        "{}<style>nav ul{{display:flex;flex-wrap:wrap;gap:1rem;padding:0;list-style:none}}.action{{display:inline-block;padding:.65rem 1rem;color:white;background:#16578c;border-radius:.5rem}}aside{{padding:1rem;background:#d9edf5}}</style>",
        site["chunks"]["Layout"].as_str().unwrap()
    ));
    site
}
