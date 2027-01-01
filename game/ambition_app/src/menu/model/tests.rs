use super::*;
use ambition_platformer2d::menu::MenuNode;

#[test]
fn items_face_wires_each_slot_from_our_catalog() {
    let owned = OwnedItems::default();
    let spec = items_spec(&ambition_platformer2d::items::Inventory::new(&owned, None), ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells(), &EquippedItems::default(), crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    let cells = crate::menu::model::flat_cells();
    assert_eq!(spec.cells.len(), cells.cells.len(), "the cube's items face has one cell per grid cell");
    // Slots are in grid order; labels are wrapped from our catalog.
    // Nothing is owned here, so each cell says it is locked, and a slot with
    // no equipment in it (an empty slot, a key item) is a blank cell.
    let catalog = ambition_platformer2d::items::test_item_catalog();
    for (idx, cell) in spec.cells.iter().enumerate() {
        assert_eq!(cell.slot.0, idx);
        if let Some((group, _)) = cells.group(idx) {
            assert_eq!(cell.action, Some(MenuPageAction::OpenItemGroup(idx, group)));
            continue;
        }
        let Some(item) = cells.item(idx).filter(|item| is_equipment(catalog, *item)) else {
            assert_eq!((cell.label.as_str(), cell.detail.as_deref()), ("", None), "cell {idx} is an empty place");
            assert_eq!(cell.action, Some(MenuPageAction::Cell(idx)), "the cursor passes an empty place too");
            continue;
        };
        let name = catalog.display_name(item).unwrap();
        {
            assert_eq!(cell.label, cell_label(name));
            assert!(!cell.owned, "{item:?} is locked: the library greys it out");
        }
    }
}

#[test]
fn owned_and_equipped_flags_reflect_inventory_state() {
    let mut owned = OwnedItems::default();
    owned.grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("grapple"), 1);
    let spec = items_spec(&ambition_platformer2d::items::Inventory::new(&owned, None), ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells(), &EquippedItems::of(ambition_platformer2d::items::test_item_catalog(), Some(ambition_platformer2d::items::test_item("grapple")), None, None), crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    let blink = &spec.cells[crate::menu::model::flat_cell("grapple")];
    assert!(blink.owned, "granted item reads owned");
    assert!(blink.equipped, "equipped item reads equipped");
    assert!(blink.action.is_some(), "owned item has an action");
    // ⭐ A LOCKED CELL STILL CARRIES THE CURSOR. Every renderer finds and
    // draws the cursor through a control's action, so a locked cell has one;
    // `effects::decide` answers it `NotOwned` and nothing changes. The
    // library greys it out (`dimmed`) and keeps its picture.
    let locked = &spec.cells[crate::menu::model::flat_cell("gunsword")];
    assert!(!locked.owned);
    assert_eq!(locked.action, Some(MenuPageAction::Use(crate::menu::model::flat_cell("gunsword"), ambition_platformer2d::items::test_item("gunsword"))), "the cursor can land on a locked cell");
    assert!(locked.action_label.is_none() && locked.icon.is_some());
}

/// The cursor is drawn on a locked cell: the lowered page has a control with
/// an action at every one of the 24 slots, so the focus lookup that walks the
/// actions (`grid_backend::cursor_focus_key`, the cube's focus sync) finds
/// each slot.
#[test]
fn every_slot_of_the_grid_can_carry_the_cursor() {
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let page = build_items_page(&ambition_platformer2d::items::Inventory::new(&OwnedItems::default(), None), catalog, &crate::menu::model::flat_cells(), &EquippedItems::default(), crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    let slots: Vec<usize> = page
        .nodes
        .iter()
        .filter_map(|node| match node {
            MenuNode::Control {
                kind: MenuControlKind::Item,
                action: Some(MenuPageAction::Equip(cell, _) | MenuPageAction::Use(cell, _) | MenuPageAction::Cell(cell) | MenuPageAction::OpenItemGroup(cell, _)),
                ..
            } => Some(*cell),
            _ => None,
        })
        .collect();
    let cells = crate::menu::model::flat_cells();
    assert_eq!(slots, (0..cells.cells.len()).collect::<Vec<_>>(), "a locked cell dropped out of the cursor's reach");
    // And each locked cell is drawn greyed out (the renderers draw the cursor
    // on a dimmed control; the renderer tests pin that).
    let dimmed = page
        .nodes
        .iter()
        .filter(|node| matches!(node, MenuNode::Control { kind: MenuControlKind::Item, dimmed: true, .. }))
        .count();
    let item_cells = cells.cells.iter().flatten().filter(|item| is_equipment(catalog, **item)).count();
    assert_eq!(dimmed, item_cells + cells.groups.len(), "nothing is owned: every item cell is greyed out");
}

/// The equipment grid holds only equipment. A key item the player carries
/// has a blank cell there (no name, icon, count or panel text) and is
/// listed on the QUEST page with its description. Jon, 2026-10-30: items
/// "that you can't equip or do not change your abilities in some way
/// should not be in this 24 cell inventory page".
#[test]
fn a_carried_key_item_is_on_the_quest_page_not_the_equipment_grid() {
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let mut owned = OwnedItems::starter(catalog);
    owned.grant(catalog, ambition_platformer2d::items::test_item("fieldsurvey"), 1);
    owned.grant(catalog, ambition_platformer2d::items::test_item("sparebattery"), 2);
    let carried = [ambition_platformer2d::items::test_item("fieldsurvey"), ambition_platformer2d::items::test_item("sparebattery")];
    for item in carried {
        assert!(!is_equipment(catalog, item), "{item:?} is not equipment");
    }
    for item in [ambition_platformer2d::items::test_item("fireball"), ambition_platformer2d::items::test_item("gunsword"), ambition_platformer2d::items::test_item("bomb"), ambition_platformer2d::items::test_item("healthcell")] {
        assert!(is_equipment(catalog, item), "{item:?} is equipment");
    }

    let spec = items_spec(&ambition_platformer2d::items::Inventory::new(&owned, None), catalog, &crate::menu::model::flat_cells(), &EquippedItems::default(), crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    for item in carried {
        let name = catalog.display_name(item).unwrap();
        assert!(
            spec.cells.iter().all(|cell| cell.label != cell_label(name)),
            "{item:?} has no cell on the equipment grid"
        );
        assert_eq!(crate::menu::model::flat_cells().cell_of(item), None);
    }

    let texts = |page: &MenuPageModel<MenuPage, MenuPageAction>| -> Vec<String> {
        page.nodes
            .iter()
            .filter_map(|node| match node {
                MenuNode::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    let quest = texts(&build_quest_page(&ambition_platformer2d::items::Inventory::new(&owned, None), catalog, &[]));
    assert!(quest.contains(&line("menu.quest.carried")), "{quest:?}");
    assert!(quest.contains(&"Field Survey".to_string()), "the QUEST page lists the survey: {quest:?}");
    assert!(quest.contains(&"Spare Battery x2".to_string()), "the QUEST page counts the batteries: {quest:?}");
    let survey = catalog.description(ambition_platformer2d::items::test_item("fieldsurvey")).unwrap();
    assert!(quest.iter().any(|text| survey.starts_with(text.as_str()) && !text.is_empty()), "no survey text: {quest:?}");
    assert!(!quest.iter().any(|text| text.starts_with("Gun-Sword")), "equipment is not on the QUEST page: {quest:?}");

    let lead = ("Bob".to_string(), "There's an inn down the street.".to_string());
    let led = texts(&build_quest_page(&ambition_platformer2d::items::Inventory::new(&owned, None), catalog, &[lead]));
    assert!(led.contains(&"Bob".to_string()) && led.contains(&"\u{201c}There's an inn down the street.\u{201d}".to_string()), "the QUEST page says what to do next: {led:?}");

    let empty = texts(&build_quest_page(&ambition_platformer2d::items::Inventory::new(&OwnedItems::default(), None), catalog, &[]));
    assert!(empty.contains(&line("menu.quest.carried_none")), "an empty bag carries no key item: {empty:?}");
}

/// Static review 2026-12-24, S25: every key item of the catalog fits on the
/// QUEST page, over its hint line, and no two lines of text overlap.
#[test]
fn every_carried_key_item_fits_on_the_quest_page() {
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let key_items: Vec<_> = catalog.items().filter(|item| !is_equipment(catalog, *item)).collect();
    assert!(key_items.len() >= 10, "premise: many key items: {}", key_items.len());
    let lead = |who: &str| (who.to_string(), "There's an inn down the street.".to_string());
    for leads in [vec![], vec![lead("Bob"), lead("Alice")]] {
        for count in 1..=key_items.len() {
            let mut owned = OwnedItems::default();
            for item in &key_items[..count] {
                owned.grant(catalog, *item, 1);
            }
            let page = build_quest_page(&ambition_platformer2d::items::Inventory::new(&owned, None), catalog, &leads);
            let names: Vec<_> = key_items[..count].iter().map(|item| catalog.display_name(*item).unwrap()).collect();
            let mut placed = Vec::new();
            for node in &page.nodes {
                if let MenuNode::Text { text, x, y, size, .. } = node {
                    if names.iter().any(|name| text == name) {
                        placed.push((*x, *y, *size, text.clone()));
                    }
                }
            }
            assert_eq!(placed.len(), count, "each item is named once: {placed:?}");
            for (at, (x, y, size, text)) in placed.iter().enumerate() {
                assert!(y + size * 0.5 < 88.0, "{count} items, {} leads: `{text}` at {y} is on the hint line", leads.len());
                for (other_x, other_y, _, other) in &placed[at + 1..] {
                    assert!(x != other_x || (y - other_y).abs() >= *size, "{count} items, {} leads: `{text}` is on `{other}`", leads.len());
                }
            }
        }
    }
}

/// A cell states each fact once: "equipped" once, a verb once.
#[test]
fn a_cell_states_each_fact_once() {
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let mut owned = OwnedItems::starter(catalog);
    owned.take(ambition_platformer2d::items::test_item("lungestance"), 1);
    let page = build_items_page(&ambition_platformer2d::items::Inventory::new(&owned, None), catalog, &crate::menu::model::flat_cells(), &EquippedItems::of(catalog, Some(ambition_platformer2d::items::test_item("gunsword")), None, None), crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    let details: Vec<String> = page
        .nodes
        .iter()
        .filter_map(|node| match node {
            MenuNode::Control { kind: MenuControlKind::Item, detail, .. } => Some(detail.clone().unwrap_or_default()),
            _ => None,
        })
        .collect();
    assert_eq!(details[crate::menu::model::flat_cell("gunsword")], "equipped");
    assert_eq!(details[crate::menu::model::flat_cell("grapple")], "equip");
    assert_eq!(details[crate::menu::model::flat_cell("healthcell")], "use | x3");
    // A cell the bag does not hold says so once, and its name fits its cell:
    // no "--" beside "not owned", no " - ???" after the name.
    assert_eq!(details[crate::menu::model::flat_cell("lungestance")], "not owned");
    assert_eq!(details[crate::menu::model::flat_cell("lightning")], "equip");
    let labels: Vec<String> = page
        .nodes
        .iter()
        .filter_map(|node| match node {
            MenuNode::Control { kind: MenuControlKind::Item, label, .. } => Some(label.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(labels[crate::menu::model::flat_cell("lightning")], cell_label("Lightning"));
    for detail in &details {
        let words: Vec<String> = detail.split(" | ").map(str::to_lowercase).collect();
        let mut unique = words.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), words.len(), "a cell repeats itself: {detail:?}");
    }
}

/// A stack shows how many the bag holds; a unique item shows no count.
#[test]
fn a_stock_of_bombs_shows_its_count_and_a_unique_item_does_not() {
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let mut owned = OwnedItems::default();
    owned.grant(catalog, ambition_platformer2d::items::test_item("bomb"), 4);
    owned.grant(catalog, ambition_platformer2d::items::test_item("grapple"), 1);
    let spec = items_spec(&ambition_platformer2d::items::Inventory::new(&owned, None), catalog, &crate::menu::model::flat_cells(), &EquippedItems::default(), crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    assert_eq!(spec.cells[crate::menu::model::flat_cell("bomb")].count, Some(4));
    assert_eq!(spec.cells[crate::menu::model::flat_cell("grapple")].count, None);
}

#[test]
fn cell_labels_wrap_and_stay_short() {
    // Long names must wrap to <= LABEL_MAX_LINES lines, each <= LABEL_WRAP_COLS
    // chars, so they never bleed across neighbouring cells.
    let label = cell_label("Puppy-Slug Gun");
    let lines: Vec<&str> = label.split('\n').collect();
    assert!(
        lines.len() <= LABEL_MAX_LINES,
        "label wraps to few lines: {label:?}"
    );
    for line in lines {
        assert!(
            line.chars().count() <= LABEL_WRAP_COLS,
            "line fits the cell: {line:?}"
        );
    }
}

#[test]
fn every_equipment_cell_has_a_published_icon() {
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let mut owned = OwnedItems::default();
    for item in catalog.items() {
        owned.grant(catalog, item, 1);
    }
    let page = build_items_page(&ambition_platformer2d::items::Inventory::new(&owned, None), catalog, &crate::menu::model::flat_cells(), &EquippedItems::default(), InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    let icons: Vec<Option<String>> = page
        .nodes
        .iter()
        .filter_map(|n| match n {
            ambition_platformer2d::menu::MenuNode::Control {
                kind: MenuControlKind::Item,
                icon,
                ..
            } => Some(icon.clone()),
            _ => None,
        })
        .collect();
    let cells = crate::menu::model::flat_cells();
    assert_eq!(icons.len(), cells.cells.len());
    for (index, (cell, icon)) in cells.cells.iter().zip(icons.iter()).enumerate() {
        if let Some((_, group)) = cells.group(index) {
            assert_eq!(icon, &group.icon, "a box with nothing chosen shows its own icon");
            continue;
        }
        let Some(item) = *cell else {
            assert!(icon.is_none(), "an empty place has no icon");
            continue;
        };
        if is_equipment(catalog, item) {
            assert_eq!(icon.as_deref(), catalog.icon(item), "{item:?}");
        } else {
            assert!(icon.is_none(), "{item:?} is not equipment");
        }
    }
}

#[test]
fn lantern_detail_shows_its_state_and_next_action() {
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let mut owned = OwnedItems::default();
    owned.grant(catalog, ambition_platformer2d::items::test_item("lantern"), 1);
    let detail = |settings: &UserSettings| {
        items_detail_slot_text(
            &Inventory::new(&owned, None),
            catalog,
            &crate::menu::model::flat_cells(),
            &EquippedItems::default(),
            Some(settings),
            MenuFocus::Item(crate::menu::model::flat_cell("lantern")),
            InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()),
        )
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join(" ")
    };
    let mut settings = UserSettings::default();
    assert!(detail(&settings).contains("On · Disable"));
    settings.choose_presentation_item("lantern", ambition_platformer2d::persistence::settings::ToggleState::Off);
    assert!(detail(&settings).contains("Off · Enable"));
}

#[test]
fn items_page_has_one_detail_panel_not_per_cell_descriptions() {
    let owned = OwnedItems::default();
    let page = build_items_page(&ambition_platformer2d::items::Inventory::new(&owned, None), ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells(), &EquippedItems::default(), crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    for node in &page.nodes {
        if let ambition_platformer2d::menu::MenuNode::Control {
            detail: Some(d),
            kind,
            ..
        } = node
        {
            if *kind == MenuControlKind::Item {
                assert!(
                    !d.contains(ambition_platformer2d::items::test_item_catalog().description(ambition_platformer2d::items::test_item("grapple")).unwrap()),
                    "grid cell must not render the full description: {d:?}"
                );
            }
        }
    }
    // The detail panel is now cursor-INDEPENDENT page data: it reserves a fixed
    // set of EMPTY dynamic-text slots (filled in place from the live cursor),
    // so the page itself never bakes the description (a hover would otherwise
    // rebuild the face and drop a `Pointer<Click>` — the deferred Bug 2).
    let has_dynamic_slots = page
        .nodes
        .iter()
        .filter(|n| matches!(n, ambition_platformer2d::menu::MenuNode::DynamicText { .. }))
        .count();
    assert!(
        has_dynamic_slots >= ITEMS_DETAIL_BODY_LINES as usize,
        "items detail panel reserves dynamic-text slots for in-place fill"
    );
    // The in-place text for a focused item renders its description (this is what
    // `kaleidoscope_sync_detail_text` writes into the dynamic slots each move).
    let slot_text = items_detail_slot_text(&ambition_platformer2d::items::Inventory::new(&owned, None), ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells(), &EquippedItems::default(), None, MenuFocus::Item(crate::menu::model::flat_cell("grapple")), InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    let joined: String = slot_text
        .iter()
        .map(|(_, s)| s.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        joined.contains(ambition_platformer2d::items::test_item_catalog().description(ambition_platformer2d::items::test_item("grapple")).unwrap()),
        "focused item's description is supplied by the in-place detail slots: {joined:?}"
    );
}

#[test]
fn system_page_top_level_shows_entry_list() {
    let settings = UserSettings::default();
    let focus = MenuFocus::System(0);
    // No entry open -> the top-level view is the SYSTEM entry list.
    let page = build_system_page(
        &settings,
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
        focus,
        0,
        None,
    );
    let entries = page
        .nodes
        .iter()
        .filter(|n| {
            matches!(
                n,
                ambition_platformer2d::menu::MenuNode::Control {
                    action: Some(MenuPageAction::OpenSystemEntry(_)),
                    ..
                }
            )
        })
        .count();
    // Radio + Video + Audio + Controls + Gameplay + Language always drill in
    // (6 rows; Shaders is no longer a top-level entry — it rides under Video).
    // Reset All Settings is always present but is an Action (no drill). The 7
    // top-level rows (6 drill entries + the Reset All Settings action) now
    // overflow the SYSTEM_VISIBLE_ROWS (6) window (Fix 2); the first window still
    // shows all 6 drill entries, so exactly 6 drill rows are emitted.
    let expected_drill = 6;
    assert_eq!(
        entries, expected_drill,
        "one drill row per non-action entry"
    );
    // No raw settings toggles leak at the top level.
    let has_setting = page.nodes.iter().any(|n| {
        matches!(
            n,
            ambition_platformer2d::menu::MenuNode::Control {
                action: Some(MenuPageAction::System(_)),
                ..
            }
        )
    });
    assert!(!has_setting, "entry list does not show raw setting toggles");
    // Edge buttons are present so rotation still works.
    let has_edges = page.nodes.iter().any(|n| {
        matches!(
            n,
            ambition_platformer2d::menu::MenuNode::Control {
                action: Some(MenuPageAction::ChangePage(_)),
                ..
            }
        )
    });
    assert!(has_edges, "System page keeps the L/R edge buttons");
}

#[test]
fn value_rows_get_decrease_and_increase_click_zones() {
    // Fix 2: a drilled-in Video screen has value rows (Slider/Cycle, e.g. Camera
    // Zoom). Each such row in the visible window gets a ◀ (dir -1) + ▶ (dir +1)
    // click zone so touch/mouse users can step both ways.
    let settings = UserSettings::default();
    let page = build_system_page(
        &settings,
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
        MenuFocus::System(0),
        0,
        Some(SystemMenuEntryId::Video),
    );
    let steps: Vec<(SettingsOptionId, i32)> = page
        .nodes
        .iter()
        .filter_map(|n| match n {
            ambition_platformer2d::menu::MenuNode::Control {
                action: Some(MenuPageAction::SystemStep(o, dir)),
                ..
            } => Some((*o, *dir)),
            _ => None,
        })
        .collect();
    assert!(
        !steps.is_empty(),
        "a value-style settings screen emits step zones"
    );
    // Every step zone is exactly -1 or +1.
    assert!(
        steps.iter().all(|(_, d)| *d == -1 || *d == 1),
        "step zones carry dir -1 or +1: {steps:?}"
    );
    // Every option that has a step zone has BOTH a decrease (-1) and increase (+1).
    let sys_model = SystemMenuModel::build(
        &settings,
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    );
    let mut value_opts: Vec<SettingsOptionId> = Vec::new();
    for (o, _) in &steps {
        if !value_opts.contains(o) {
            value_opts.push(*o);
        }
    }
    for opt in value_opts {
        assert!(
            is_value_setting_row(&sys_model, opt),
            "{opt:?} with a step zone is a value (Slider/Cycle) row"
        );
        assert!(
            steps.contains(&(opt, -1)),
            "{opt:?} has a decrease (dir -1) zone"
        );
        assert!(
            steps.contains(&(opt, 1)),
            "{opt:?} has an increase (dir +1) zone"
        );
    }
    // A non-value row (DisplayMode is a Cycle, but a pure Toggle like ShowFps is
    // NOT a value row in the keyboard's LEFT/RIGHT sense the way Slider/Cycle are)
    // never gets a step zone unless it is genuinely a value kind.
    assert!(
        !steps
            .iter()
            .any(|(o, _)| !is_value_setting_row(&sys_model, *o)),
        "only value rows get step zones"
    );
}

#[test]
fn system_page_drilled_into_video_shows_curated_options_and_back() {
    let mut settings = UserSettings::default();
    settings.video.show_fps = true;
    let focus = MenuFocus::System(0);
    // Drill into Video -> its curated options (from the SYSTEM IR) + a Back row.
    let page = build_system_page(
        &settings,
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
        focus,
        0,
        Some(SystemMenuEntryId::Video),
    );
    let options: Vec<_> = page
        .nodes
        .iter()
        .filter_map(|n| match n {
            ambition_platformer2d::menu::MenuNode::Control {
                action: Some(MenuPageAction::System(o)),
                ..
            } => Some(*o),
            _ => None,
        })
        .collect();
    // The Video screen leads with the transactional Quality Profile row, then the
    // basic video rows.
    assert_eq!(
        &options[..4],
        &[
            SettingsOptionId::VisualQuality,
            SettingsOptionId::RainOnCharacters,
            SettingsOptionId::DisplayMode,
            SettingsOptionId::CameraZoom,
        ]
    );
    // Video opens the Shaders page.
    let sys_model = SystemMenuModel::build(
        &settings,
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    );
    let all_rows = system_rows(&sys_model, Some(SystemMenuEntryId::Video));
    assert!(all_rows.contains(&SystemRow::Entry(SystemMenuEntryId::Shaders)));
    let shader_rows = system_rows(&sys_model, Some(SystemMenuEntryId::Shaders));
    for shader in [
        SettingsOptionId::ShaderStrength,
        SettingsOptionId::ShaderVignetteStrength,
    ] {
        assert!(
            shader_rows.contains(&SystemRow::Setting(shader)),
            "{shader:?} is reachable under Video"
        );
    }

    // The FPS Overlay row reflects the ON state we set above. ShowFps now sits
    // past the first visible window (the full player-facing Video set leads the
    // screen), so verify the live label off the IR rather than the windowed page.
    let video_entry = sys_model.entry(SystemMenuEntryId::Video).unwrap();
    let SystemMenuTarget::Settings(opts) = &video_entry.target else {
        panic!("video drills into a settings screen");
    };
    let fps = opts
        .iter()
        .find(|o| o.id == SettingsOptionId::ShowFps)
        .expect("ShowFps is on the Video screen");
    assert_eq!(fps.value_label, "ON", "FPS Overlay reflects the ON state");

    // The screen ends with a Back row.
    assert_eq!(
        all_rows.last(),
        Some(&SystemRow::Back),
        "an open entry ends with a Back row"
    );
    // Scrolling to the end brings the Back row into the rendered window.
    let end_start = system_max_window_start(all_rows.len(), SYSTEM_VISIBLE_ROWS);
    let page_end = build_system_page(
        &settings,
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
        MenuFocus::System(all_rows.len() - 1),
        end_start,
        Some(SystemMenuEntryId::Video),
    );
    let has_back = page_end.nodes.iter().any(|n| {
        matches!(
            n,
            ambition_platformer2d::menu::MenuNode::Control {
                action: Some(MenuPageAction::CloseSystemEntry),
                ..
            }
        )
    });
    assert!(has_back, "scrolling to the end renders the Back row");
}

#[test]
fn system_setting_label_tracks_settings_changes() {
    let mut settings = UserSettings::default();
    let model0 = SystemMenuModel::build(
        &settings,
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    );
    let off = system_row_label(&model0, SystemRow::Setting(SettingsOptionId::QuestHud));
    settings.gameplay.quest_hud_visible = !settings.gameplay.quest_hud_visible;
    let model1 = SystemMenuModel::build(
        &settings,
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    );
    let on = system_row_label(&model1, SystemRow::Setting(SettingsOptionId::QuestHud));
    assert_ne!(off, on, "toggling the setting changes the row label");
}

/// A row's height comes from the list's room, so it is the same on a screen
/// with two rows and on one that scrolls.
#[test]
fn each_system_screen_has_rows_of_one_height() {
    let heights: Vec<f32> = [None, Some(SystemMenuEntryId::Audio), Some(SystemMenuEntryId::Video), Some(SystemMenuEntryId::Language)]
        .into_iter()
        .flat_map(|screen| build_system_page(&UserSettings::default(), &Default::default(), &Default::default(),
            MenuFocus::System(0), 0, screen).nodes)
        .filter_map(|node| match node {
            MenuNode::Control { kind: MenuControlKind::OptionToggle, rect, label, .. } => {
                // The step zones of a value row draw its arrows.
                assert!(!(label.contains("Volume") && label.contains("< >")), "{label}");
                Some(rect.h)
            }
            _ => None,
        })
        .collect();
    assert!(heights.len() > 12);
    assert!(heights.iter().all(|height| *height == heights[0]), "{heights:?}");
}

#[test]
fn map_and_quest_edge_buttons_are_focusable() {
    // Fix 1: a page with no cursor stops of its own (the Quest page) builds
    // real, focusable L/R edge buttons. The focus HIGHLIGHT is now applied in place from the live cursor
    // (`kaleidoscope_sync_focus_visuals`) rather than baked into the page data,
    // so the page only needs to emit the two clickable edge controls; landing on
    // one after a page turn highlights it without a rebuild.
    for page in [MenuPage::Quest] {
        let model = build_quest_page(&ambition_platformer2d::items::Inventory::new(&OwnedItems::default(), None), ambition_platformer2d::items::test_item_catalog(), &[]);
        // Both edge buttons exist as Action controls with a ChangePage action.
        let edges: Vec<_> = model
            .nodes
            .iter()
            .filter(|n| {
                matches!(
                    n,
                    ambition_platformer2d::menu::MenuNode::Control {
                        kind: MenuControlKind::Action,
                        action: Some(MenuPageAction::ChangePage(_)),
                        ..
                    }
                )
            })
            .collect();
        assert_eq!(edges.len(), 2, "{page:?} has both L/R edge buttons");
        // The page data is cursor-independent: NO edge button is baked selected.
        let any_baked_selected = model.nodes.iter().any(|n| {
            matches!(
                n,
                ambition_platformer2d::menu::MenuNode::Control {
                    selected: true,
                    action: Some(MenuPageAction::ChangePage(_)),
                    ..
                }
            )
        });
        assert!(
            !any_baked_selected,
            "{page:?} edge highlight is applied in place, not baked"
        );
    }
}

#[test]
fn short_system_screens_show_every_row_without_an_indicator() {
    // Fix 3/4: a screen that fits shows all rows and adds NO scroll indicator.
    let rows: Vec<SystemRow> = (0..SYSTEM_VISIBLE_ROWS)
        .map(|i| SystemRow::Option(SystemOptionId::Radio(i)))
        .collect();
    let (window, indicator) = system_visible_window(&rows, 0, SYSTEM_VISIBLE_ROWS);
    assert_eq!(window.len(), rows.len(), "all rows visible when they fit");
    assert!(indicator.is_none(), "no indicator for a short screen");
    // Absolute indices are identity for a non-windowed list.
    for (slot, (abs, _)) in window.iter().enumerate() {
        assert_eq!(slot, *abs);
    }
}

#[test]
fn long_system_screens_window_the_list_and_follow_the_cursor() {
    // Fix 3/4: a Radio-sized screen (26 rows) windows to SYSTEM_VISIBLE_ROWS and
    // the window follows the cursor, mapping windowed slots back to absolute rows.
    let total = 26usize;
    let rows: Vec<SystemRow> = (0..total)
        .map(|i| SystemRow::Option(SystemOptionId::Radio(i)))
        .collect();

    // Cursor at the top: window starts at 0, indicator reads "1/26".
    let (window, indicator) = system_visible_window(&rows, 0, SYSTEM_VISIBLE_ROWS);
    assert_eq!(window.len(), SYSTEM_VISIBLE_ROWS, "list is windowed");
    assert_eq!(window.first().unwrap().0, 0);
    assert_eq!(indicator.as_deref(), Some("1/26"));

    // Cursor mid-list: the focused absolute row stays inside the rendered window.
    let focused = 13;
    let (window, indicator) = system_visible_window(&rows, focused, SYSTEM_VISIBLE_ROWS);
    assert_eq!(window.len(), SYSTEM_VISIBLE_ROWS);
    assert!(
        window.iter().any(|(abs, _)| *abs == focused),
        "the focused row scrolls into the visible window"
    );
    assert_eq!(
        indicator.as_deref(),
        Some("14/26"),
        "1-based n/total indicator"
    );

    // Cursor at the bottom: the window clamps to the list end (no overflow).
    let (window, _) = system_visible_window(&rows, total - 1, SYSTEM_VISIBLE_ROWS);
    assert_eq!(window.len(), SYSTEM_VISIBLE_ROWS);
    assert_eq!(window.last().unwrap().0, total - 1, "last row reachable");
}

#[test]
fn long_system_page_renders_only_a_window_of_clickable_rows() {
    // The built System page for a long Radio screen renders exactly
    // SYSTEM_VISIBLE_ROWS option controls (all clickable), not all 26.
    let settings = UserSettings::default();
    let radio = RadioSnapshot {
        stations: (0..26).map(|i| (i, format!("Station {i}"))).collect(),
        active: Some(0),
        ..Default::default()
    };
    let focus = MenuFocus::System(13);
    let sys_model = SystemMenuModel::build(&settings, &radio, &DevSnapshot::default());
    let rows = system_rows(&sys_model, Some(SystemMenuEntryId::Radio));
    // Cursor-derived window (no override) keeps the focused station in view.
    let window_start = system_window_start(&rows, focus, SYSTEM_VISIBLE_ROWS);
    let page = build_system_page(
        &settings,
        &radio,
        &DevSnapshot::default(),
        focus,
        window_start,
        Some(SystemMenuEntryId::Radio),
    );
    let option_rows = page
        .nodes
        .iter()
        .filter(|n| {
            matches!(
                n,
                ambition_platformer2d::menu::MenuNode::Control {
                    action: Some(MenuPageAction::SystemOption(_)),
                    ..
                }
            )
        })
        .count();
    assert_eq!(
        option_rows, SYSTEM_VISIBLE_ROWS,
        "a long Radio screen renders only the visible window of station rows"
    );
    // The window includes the focused station (index 13). The highlight itself
    // is applied IN PLACE from the live cursor (not baked as `selected`), so the
    // page only needs to RENDER the focused row inside the window.
    let has_focused = page.nodes.iter().any(|n| {
        matches!(
            n,
            ambition_platformer2d::menu::MenuNode::Control {
                action: Some(MenuPageAction::SystemOption(SystemOptionId::Radio(13))),
                ..
            }
        )
    });
    assert!(
        has_focused,
        "the focused station scrolls into the visible window"
    );
}

#[test]
fn scrollbar_thumb_geometry_reflects_window_and_total() {
    // Fix 1: thumb size = visible/total; start = window fraction of travel.
    // 26-row list, 6 visible: size = 6/26 ≈ 0.2308.
    let total = 26usize;
    let (start_top, size) = system_scrollbar_thumb(0, total, SYSTEM_VISIBLE_ROWS);
    assert!(
        (size - SYSTEM_VISIBLE_ROWS as f32 / total as f32).abs() < 1e-4,
        "thumb size = visible/total: {size}"
    );
    assert!(
        size < 1.0,
        "an overflowing list scrolls (thumb < full track)"
    );
    assert!(
        (start_top - 0.0).abs() < 1e-4,
        "top window → thumb at the top"
    );

    // Bottom window → thumb at the bottom (start == 1.0).
    let max = system_max_window_start(total, SYSTEM_VISIBLE_ROWS);
    let (start_bottom, _) = system_scrollbar_thumb(max, total, SYSTEM_VISIBLE_ROWS);
    assert!(
        (start_bottom - 1.0).abs() < 1e-4,
        "bottom window → thumb start 1.0: {start_bottom}"
    );

    // A mid window lands between.
    let (start_mid, _) = system_scrollbar_thumb(max / 2, total, SYSTEM_VISIBLE_ROWS);
    assert!(
        start_mid > 0.0 && start_mid < 1.0,
        "mid window → thumb mid-track: {start_mid}"
    );
}

#[test]
fn long_system_page_emits_one_scrollbar_node_with_thumb() {
    // Fix 1: a long Radio screen emits exactly one Scrollbar control carrying the
    // thumb geometry (the lib draws the track + thumb from it).
    let settings = UserSettings::default();
    let radio = RadioSnapshot {
        stations: (0..26).map(|i| (i, format!("Station {i}"))).collect(),
        active: Some(0),
        ..Default::default()
    };
    let page = build_system_page(
        &settings,
        &radio,
        &DevSnapshot::default(),
        MenuFocus::System(0),
        0,
        Some(SystemMenuEntryId::Radio),
    );
    let thumbs: Vec<_> = page
        .nodes
        .iter()
        .filter_map(|n| match n {
            ambition_platformer2d::menu::MenuNode::Control {
                kind: MenuControlKind::Scrollbar,
                thumb: Some(t),
                ..
            } => Some(*t),
            _ => None,
        })
        .collect();
    assert_eq!(thumbs.len(), 1, "exactly one scrollbar node with a thumb");
    assert!(thumbs[0].size < 1.0, "thumb shows the list scrolls");
    assert!(
        (thumbs[0].start - 0.0).abs() < 1e-4,
        "top window → thumb top"
    );

    // A short screen emits NO scrollbar node. A 3-station Radio screen (3 rows + Back = 4) fits
    // inside SYSTEM_VISIBLE_ROWS, so no scrollbar is drawn.
    let short_radio = RadioSnapshot {
        stations: (0..3).map(|i| (i, format!("Station {i}"))).collect(),
        active: Some(0),
        ..Default::default()
    };
    let short_page = build_system_page(
        &settings,
        &short_radio,
        &DevSnapshot::default(),
        MenuFocus::System(0),
        0,
        Some(SystemMenuEntryId::Radio),
    );
    let any_scrollbar = short_page.nodes.iter().any(|n| {
        matches!(
            n,
            ambition_platformer2d::menu::MenuNode::Control {
                kind: MenuControlKind::Scrollbar,
                ..
            }
        )
    });
    assert!(!any_scrollbar, "a fitting list draws no scrollbar");
}

#[test]
fn viewer_left_button_turns_to_the_right_neighbor() {
    // Pressing LEFT rotates the cube left, bringing the +1 ring neighbour to
    // front (matches the demo's page_on_viewer_left = index + 1).
    assert_eq!(MenuPage::Items.on_viewer_left(), MenuPage::Map);
    assert_eq!(MenuPage::Items.on_viewer_right(), MenuPage::System);
    let owned = OwnedItems::default();
    let page = build_items_page(&ambition_platformer2d::items::Inventory::new(&owned, None), ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells(), &EquippedItems::default(), crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    let left = page.nodes.iter().find_map(|n| match n {
        ambition_platformer2d::menu::MenuNode::Control {
            action: Some(MenuPageAction::ChangePage(p)),
            rect,
            ..
        } if rect.x < 10.0 => Some(*p),
        _ => None,
    });
    assert_eq!(
        left,
        Some(MenuPage::Map),
        "left edge button turns to viewer-left page"
    );
}

#[test]
fn the_radio_screen_says_what_is_playing() {
    let radio = RadioSnapshot {
        stations: (0..3).map(|i| (i, format!("Station {i}"))).collect(),
        active: Some(0),
        now_playing: Some("Galvanic March \u{00b7} Howl".into()),
    };
    let texts = |open| {
        build_system_page(&UserSettings::default(), &radio, &DevSnapshot::default(), MenuFocus::System(0), 0, open)
            .nodes
            .into_iter()
            .filter_map(|n| match n {
                ambition_platformer2d::menu::MenuNode::Text { text, .. } => Some(text),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    // The line's words are the host's text file's.
    let now_playing = crate::app::host_pack::host_text()
        .fill("menu.system.now_playing", &[("name", &"Galvanic March \u{00b7} Howl")]);
    assert!(
        texts(Some(SystemMenuEntryId::Radio)).contains(&now_playing),
        "{:?}",
        texts(Some(SystemMenuEntryId::Radio))
    );
    assert!(!texts(None).contains(&now_playing), "only the Radio screen names it");
}

/// The pause menu's pages wear the colours the host's file states
/// (`data/menu_look.ron`): the items page's detail panel, its header and its
/// body lines, and a placeholder page's backdrop, title and line.
#[test]
fn the_menu_wears_what_the_host_file_states() {
    let look = menu_look();
    let items = build_items_page(&ambition_platformer2d::items::Inventory::new(&OwnedItems::default(), None), ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells(), &EquippedItems::default(), crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    let panel = items.nodes.iter().find_map(|node| match node {
        MenuNode::Panel { rect, color, .. } if *rect == DETAIL_PANEL_RECT => Some(*color),
        _ => None,
    });
    assert_eq!(panel, Some(colour(look.panel)), "the detail panel");
    let header = items.nodes.iter().find_map(|node| match node {
        MenuNode::Text { text, color, .. } if *text == line("menu.items.selected") => Some(*color),
        _ => None,
    });
    assert_eq!(header, Some(colour(look.heading)), "the detail panel's header");
    let body: Vec<_> = items
        .nodes
        .iter()
        .filter_map(|node| match node {
            MenuNode::DynamicText { slot, color, .. } if (ITEMS_DETAIL_BODY_SLOT0..ITEMS_DETAIL_BODY_SLOT0 + ITEMS_DETAIL_BODY_LINES).contains(slot) => Some(*color),
            _ => None,
        })
        .collect();
    assert!(!body.is_empty() && body.iter().all(|color| *color == colour(look.body)), "the body lines: {body:?}");

    let placeholder = build_quest_page(&ambition_platformer2d::items::Inventory::new(&OwnedItems::default(), None), ambition_platformer2d::items::test_item_catalog(), &[]);
    assert_eq!(placeholder.background, colour(look.page), "the quest page's backdrop");
    let inks: Vec<_> = placeholder
        .nodes
        .iter()
        .filter_map(|node| match node {
            MenuNode::Text { text, color, .. } => Some((text.clone(), *color)),
            _ => None,
        })
        .collect();
    assert!(inks.contains(&(line("menu.quest.title"), colour(look.heading))), "the quest page's title: {inks:?}");
    let none = line("menu.quest.carried_none");
    assert!(inks.contains(&(none, colour(look.placeholder_body))), "the quest page's empty line: {inks:?}");
}

#[test]
fn a_held_weapon_is_owned_in_its_owners_cells_and_detail_panel() {
    let bag = OwnedItems::default();
    let items = ambition_platformer2d::items::test_item_catalog();
    let inventory = Inventory::new(&bag, Some(ambition_platformer2d::items::test_item("gunsword")));
    let equipped = EquippedItems::of(items, inventory.in_hand, None, None);
    let spec = items_spec(&inventory, items, &crate::menu::model::flat_cells(), &equipped, crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    assert!(spec.cells[crate::menu::model::flat_cell("gunsword")].owned);
    assert!(spec.cells[crate::menu::model::flat_cell("gunsword")].equipped);
    let detail = items_detail_slot_text(&inventory, items, &crate::menu::model::flat_cells(), &equipped, None, MenuFocus::Item(crate::menu::model::flat_cell("gunsword")), InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    assert!(!detail.iter().any(|(_, text)| text.contains(&line("menu.items.not_owned"))));
}

#[test]
fn each_layout_publishes_its_item_details_inside_the_panel() {
    let portrait = crate::menu::regions::MenuRegion(Some(bevy::math::Rect::from_corners(
        bevy::math::Vec2::ZERO, bevy::math::Vec2::new(400.0, 720.0))));
    let owned = OwnedItems::default();
    let inventory = ambition_platformer2d::items::Inventory::new(&owned, None);
    let catalog = ambition_platformer2d::items::test_item_catalog();
    for layout in [InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()), InventoryLayout::for_region(Some(&portrait))] {
        let page = build_items_page(&inventory, catalog, &crate::menu::model::flat_cells(), &Default::default(), layout);
        let bounds = layout.detail_rect();
        let slots: Vec<_> = page.nodes.iter().filter_map(|node| match node {
            MenuNode::DynamicText { slot, y, size, .. } => Some((*slot, *y, *size)),
            _ => None,
        }).collect();
        for (index, (_, y, size)) in slots.iter().enumerate() {
            assert!(*y >= bounds.y && *y + size <= bounds.y + bounds.h);
            if let Some((_, next_y, _)) = slots.get(index + 1) {
                assert!(*y + size <= *next_y, "detail lines must have separate space");
            }
        }
        for (cell, item) in crate::menu::model::flat_cells().cells.into_iter().enumerate().filter_map(|(cell, item)| Some((cell, item?))) {
            let text = items_detail_slot_text(&inventory, catalog, &crate::menu::model::flat_cells(), &Default::default(), None, MenuFocus::Item(cell), layout);
            assert_eq!(slots.iter().map(|(slot, _, _)| *slot).collect::<Vec<_>>(),
                text.iter().map(|(slot, _)| *slot).collect::<Vec<_>>());
            let joined = text.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(" ");
            assert!(joined.starts_with(catalog.display_name(item).unwrap()));
            assert!(joined.contains(&line("menu.items.not_owned")));
        }
    }
}

/// The costumes are one box of the equipment page. It shows the costume that
/// is on, opens into a page of the grid's own size with the way back first,
/// and a worn costume's cell takes it off.
#[test]
fn the_costume_box_opens_into_a_page_of_costumes() {
    use crate::menu::effects::{decide, MenuAction};
    use ambition_platformer2d::items::{test_item, Inventory};
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let mut bag = OwnedItems::default();
    for id in ["scoutbow", "ninjacostume"] {
        bag.grant(catalog, test_item(id), 1);
    }
    let owned = Inventory::new(&bag, None);
    let bow = test_item("scoutbow");
    let equipped = EquippedItems::of(catalog, None, None, Some(bow));

    let top = shipped_cells();
    let (index, group) = top.groups.iter().enumerate().find(|(_, group)| group.items.contains(&bow)).expect("a box holds the bow");
    let layout = InventoryLayout::default().for_cells(&top);
    let node = &items_spec(&owned, catalog, &top, &equipped, layout).cells[group.cell];
    assert_eq!(node.action, Some(MenuPageAction::OpenItemGroup(group.cell, index)));
    assert_eq!(node.icon.as_deref(), catalog.icon(bow), "the box shows what is worn");
    for item in &group.items {
        assert_eq!(top.cell_of(*item), None, "a grouped item has no cell of its own");
    }

    let page = shipped_cells().opened(Some(index));
    assert_eq!(page.cells.len(), top.cells.len(), "the page keeps the grid's size");
    let nodes = items_spec(&owned, catalog, &page, &equipped, layout).cells;
    assert_eq!(nodes[0].action, Some(MenuPageAction::CloseItemGroup));
    assert_eq!(page.landing(&equipped), page.cell_of(bow).unwrap());
    assert_eq!(page.landing(&EquippedItems::default()), 1);
    assert_eq!(decide(catalog, bow, &owned, &equipped), MenuAction::TakeOff(bow));
    assert_eq!(decide(catalog, test_item("ninjacostume"), &owned, &equipped), MenuAction::Equip(test_item("ninjacostume")));
    assert_eq!(decide(catalog, test_item("piratecostume"), &owned, &equipped), MenuAction::NotOwned(test_item("piratecostume")));
}

/// The things the player keeps are in one box, and each cell says whether it
/// is on, off, unlocked or locked.
#[test]
fn what_the_player_keeps_shares_a_box_and_shows_its_state() {
    use ambition_platformer2d::items::test_item;
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let mut bag = OwnedItems::default();
    for id in ["lantern", "metaldetector", "flight"] {
        bag.grant(catalog, test_item(id), 1);
    }
    let owned = Inventory::new(&bag, None);
    let mut settings = UserSettings::default();
    settings.choose_presentation_item("lantern", ToggleState::Off);
    settings.choose_presentation_item("metaldetector", ToggleState::On);

    let top = shipped_cells().with_switches(catalog, Some(&settings));
    let boxes: Vec<_> = catalog
        .items()
        .filter(|item| standing_state(&owned, catalog, &[], *item).is_some())
        .map(|item| top.groups.iter().position(|group| group.items.contains(&item)).unwrap_or_else(|| panic!("{:?} has no box", catalog.id(item))))
        .collect();
    assert!(boxes.len() > 2 && boxes.windows(2).all(|pair| pair[0] == pair[1]), "they are in more than one box");

    let layout = InventoryLayout::default().for_cells(&top);
    let page = shipped_cells().opened(Some(boxes[0])).with_switches(catalog, Some(&settings));
    let nodes = items_spec(&owned, catalog, &page, &EquippedItems::default(), layout).cells;
    for (id, state, on) in [("lantern", "OFF", false), ("metaldetector", "ON", true), ("flight", "UNLOCKED", true), ("roll", "LOCKED", false)] {
        let node = &nodes[page.cell_of(test_item(id)).unwrap()];
        assert_eq!(node.state.as_deref(), Some(state), "{id}");
        assert_eq!(node.important, on, "{id}: the accent is for what is on");
    }
}

/// Items that replace each other are one choice, so they share one box: the
/// abilities of one exclusive slot, the held items and the costumes. No item
/// that the player starts with and can put on is left out of the page.
#[test]
fn items_that_replace_each_other_share_a_box() {
    use std::collections::BTreeMap;
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let cells = crate::menu::model::shipped_cells();
    let box_of = |item| cells.groups.iter().position(|group| group.items.contains(&item));
    let mut choices: BTreeMap<String, Vec<Item>> = BTreeMap::new();
    let owned = OwnedItems::starter(catalog);
    for item in catalog.items().filter(|item| owned.has(*item) && is_equipment(catalog, *item)) {
        assert!(box_of(item).is_some() || cells.cell_of(item).is_some(), "the page has no place for {:?}", catalog.id(item));
        let choice = match catalog.category(item) {
            Some(ItemCategory::Held) => "held".to_owned(),
            Some(ItemCategory::Costume) => "costume".to_owned(),
            _ => match catalog.wears(item).and_then(|worn| worn.exclusive_slot.clone()) {
                Some(slot) => slot,
                None => continue,
            },
        };
        choices.entry(choice).or_default().push(item);
    }
    for (choice, items) in choices.into_iter().filter(|(_, items)| items.len() > 1) {
        let first = box_of(items[0]);
        assert!(first.is_some(), "the `{choice}` items have no box");
        for item in items {
            assert_eq!(box_of(item), first, "{:?} replaces the others of `{choice}`", catalog.id(item));
        }
    }
}
