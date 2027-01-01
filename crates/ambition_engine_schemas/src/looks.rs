//! The `looks` and `look_shader` schemas: the rows of a game's looks, and each
//! WGSL file that one of them draws with.

use std::sync::Arc;

use ambition_content_pack::{
    AggregateOutcome, Aggregation, CapabilityId, ContentSchemaHandler, DiagnosticCode, FacetOutcome, FacetSource, LoweredFragment,
    PendingRef, RuntimeDisposition, SchemaId, SchemaRegistration, SchemaVersion,
};
use ambition_platformer2d_world::looks::{is_engine_shader, LookFile, LookShaders, LOOKS_SCHEMA, LOOK_SHADER_SCHEMA, SHADER_PRELUDE};
use ambition_platformer2d_world::rooms::WORLD_CAPABILITY;

pub fn looks_schema() -> SchemaRegistration {
    registration(LOOKS_SCHEMA, Arc::new(LooksSchema),
        "Looks by name: effects or a shader on the picture of a character, of a prop, or of a body while it holds a status.")
}

pub fn look_shader_schema() -> SchemaRegistration {
    registration(LOOK_SHADER_SCHEMA, Arc::new(LookShaderSchema),
        "One WGSL file with `fn look(in: LookIn) -> vec4<f32>`, which a row of `looks` names by its path.")
}

fn registration(id: &'static str, handler: Arc<dyn ContentSchemaHandler>, doc: &'static str) -> SchemaRegistration {
    SchemaRegistration {
        id: SchemaId::new(id),
        version: SchemaVersion(1),
        capability: CapabilityId::new(WORLD_CAPABILITY),
        disposition: RuntimeDisposition::Runtime,
        doc,
        handler,
    }
}

struct LooksSchema;

impl ContentSchemaHandler for LooksSchema {
    fn check(&self, facet: &FacetSource<'_>, out: &mut FacetOutcome) {
        use ambition_characters::actor::character_catalog::CHARACTER_SCHEMA;
        use ambition_projectiles::content_schema::PROJECTILE_VISUAL_SCHEMA;
        use ambition_sprite_sheet::prop_sheets::PROP_SHEET_ROW_SCHEMA;
        let file = match facet.parse::<LookFile>() {
            Ok(file) => file,
            Err(diagnostic) => return out.report(diagnostic),
        };
        let id = facet.content_id_in(LOOKS_SCHEMA, "rules");
        for problem in file.problems() {
            out.report(facet.diagnostic(DiagnosticCode::MalformedSource, problem).about(id.clone()));
        }
        if out.failed() {
            return;
        }
        out.define(id.clone(), format!("{file:?}"));
        for (_, row) in file.rows() {
            for character in &row.worn_by.characters {
                out.refer(PendingRef::new(SchemaId::new(CHARACTER_SCHEMA), character, "character", id.clone(), "characters"));
            }
            for prop in &row.worn_by.props {
                out.refer(PendingRef::new(SchemaId::new(PROP_SHEET_ROW_SCHEMA), prop, "prop sheet", id.clone(), "props"));
            }
            for shot in &row.worn_by.projectiles {
                out.refer(PendingRef::new(SchemaId::new(PROJECTILE_VISUAL_SCHEMA), shot, "projectile visual", id.clone(), "projectiles"));
            }
            if let Some(shader) = row.shader.as_ref().filter(|shader| !is_engine_shader(shader)) {
                out.refer(PendingRef::new(SchemaId::new(LOOK_SHADER_SCHEMA), shader, "look shader", id.clone(), "shader"));
            }
        }
        out.lower(file);
    }
}

struct LookShaderSchema;

impl ContentSchemaHandler for LookShaderSchema {
    fn check(&self, facet: &FacetSource<'_>, out: &mut FacetOutcome) {
        if let Some(problem) = shader_problem(facet.text) {
            out.report(facet.diagnostic(DiagnosticCode::MalformedSource, problem));
            return;
        }
        out.define(facet.content_id_in(LOOK_SHADER_SCHEMA, facet.declared_path), facet.text.to_owned());
        out.lower::<(String, Arc<str>)>((facet.declared_path.to_owned(), facet.text.into()));
    }

    fn aggregate(&self, fragments: &[LoweredFragment<'_>], out: &mut AggregateOutcome) -> Aggregation {
        out.lower::<LookShaders>(fragments.iter().filter_map(|fragment| fragment.get::<(String, Arc<str>)>().cloned()).collect());
        Aggregation::Defined
    }
}

/// Why the text is not a look shader: the compiler's words, with the line of
/// the author's file. A shader that does not compile draws nothing, so it is
/// refused here, where the last good one stays in the game.
pub fn shader_problem(text: &str) -> Option<String> {
    let before = SHADER_PRELUDE.replace("#{MATERIAL_BIND_GROUP}", "2");
    let whole = format!("{before}{text}\n@fragment fn probe() -> @location(0) vec4<f32> {{ var in: LookIn; return look(in) + sprite(in.uv) * param(0) * row_color(0) * noise(in.uv) * picture(in.uv); }}\n");
    let skipped = before.lines().count() as u32;
    let lines = text.lines().count() as u32;
    let at = |line: u32| if (1..=lines).contains(&line.saturating_sub(skipped)) { format!("line {}: ", line - skipped) } else { String::new() };
    let module = match naga::front::wgsl::parse_str(&whole) {
        Ok(module) => module,
        Err(error) => {
            let line = error.location(&whole).map_or(0, |place| place.line_number);
            return Some(format!("{}{}", at(line), error.message()));
        }
    };
    let error = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).err()?;
    let line = error.location(&whole).map_or(0, |place| place.line_number);
    Some(format!("{}{}", at(line), error.emit_to_string(&whole).lines().next().unwrap_or("it is not valid")))
}

#[cfg(test)]
mod tests {
    use super::shader_problem;
    use ambition_platformer2d_world::looks::ENGINE_SHADERS;

    #[test]
    fn the_engine_shaders_compile() {
        for (name, text) in ENGINE_SHADERS {
            assert_eq!(shader_problem(text), None, "{name}");
        }
    }

    #[test]
    fn a_shader_that_does_not_compile_names_its_line() {
        assert_eq!(shader_problem("fn look(in: LookIn) -> vec4<f32> {\n  return vec4<f32>(in.color.rgb * param(1), noise(in.uv));\n}"), None);
        let wrong = shader_problem("fn look(in: LookIn) -> vec4<f32> {\n  let a = 1.0;\n  return in.colour;\n}").unwrap();
        assert!(wrong.starts_with("line 3: ") && wrong.contains("colour"), "{wrong}");
        let wrong = shader_problem("fn other() -> f32 { return 1.0; }").unwrap();
        assert!(wrong.contains("look"), "{wrong}");
    }
}
