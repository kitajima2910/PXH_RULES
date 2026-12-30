pub const PXH_HMC_MD: &str = include_str!("../PXH_HMC.md");
pub const SECURITY_POLICY_JSON: &str = include_str!("../core/security-policy.json");
pub const PROJECT_CONFIG_TEMPLATE_JSON: &str =
    include_str!("../core/templates/project-config.template.json");
pub const TOOLS_REGISTRY_JSON: &str = include_str!("../registry/tools.json");
pub const SKILLS_REGISTRY_JSON: &str = include_str!("../registry/skills.json");
pub const ADAPTIVE_WORKFLOW_JSON: &str = include_str!("../workflows/adaptive.json");

pub const CORE_RULES: &[(&str, &str)] = &[
    ("core/rules/core.md", include_str!("../core/rules/core.md")),
    (
        "core/rules/security.md",
        include_str!("../core/rules/security.md"),
    ),
    (
        "core/rules/ui-ux.md",
        include_str!("../core/rules/ui-ux.md"),
    ),
    (
        "core/rules/testing.md",
        include_str!("../core/rules/testing.md"),
    ),
    (
        "core/rules/android.md",
        include_str!("../core/rules/android.md"),
    ),
    ("core/rules/game.md", include_str!("../core/rules/game.md")),
    (
        "core/rules/review.md",
        include_str!("../core/rules/review.md"),
    ),
];

pub const DOC_TEMPLATES: &[(&str, &str)] = &[
    ("SPEC.md", include_str!("../core/templates/docs/SPEC.md")),
    (
        "ROADMAP.md",
        include_str!("../core/templates/docs/ROADMAP.md"),
    ),
    ("TASKS.md", include_str!("../core/templates/docs/TASKS.md")),
    (
        "DECISIONS.md",
        include_str!("../core/templates/docs/DECISIONS.md"),
    ),
];

pub const SCHEMAS: &[(&str, &str)] = &[
    (
        "schemas/global-config.schema.json",
        include_str!("../schemas/global-config.schema.json"),
    ),
    (
        "schemas/project-config.schema.json",
        include_str!("../schemas/project-config.schema.json"),
    ),
    (
        "schemas/skill.schema.json",
        include_str!("../schemas/skill.schema.json"),
    ),
    (
        "schemas/tool.schema.json",
        include_str!("../schemas/tool.schema.json"),
    ),
    (
        "schemas/adapter.schema.json",
        include_str!("../schemas/adapter.schema.json"),
    ),
];

pub const WORKFLOWS: &[(&str, &str)] = &[
    ("workflows/adaptive.json", ADAPTIVE_WORKFLOW_JSON),
    (
        "workflows/architecture.md",
        include_str!("../workflows/architecture.md"),
    ),
    (
        "workflows/doc-sync.md",
        include_str!("../workflows/doc-sync.md"),
    ),
    (
        "workflows/engineering.md",
        include_str!("../workflows/engineering.md"),
    ),
    (
        "workflows/game-3d.md",
        include_str!("../workflows/game-3d.md"),
    ),
    (
        "workflows/review.md",
        include_str!("../workflows/review.md"),
    ),
    ("workflows/ui-ux.md", include_str!("../workflows/ui-ux.md")),
    (
        "workflows/testing-debug.md",
        include_str!("../workflows/testing-debug.md"),
    ),
];

pub const ADAPTER_MANIFESTS: &[(&str, &str)] = &[
    (
        "adapters/claude-code.json",
        include_str!("../adapters/claude-code.json"),
    ),
    (
        "adapters/codex.json",
        include_str!("../adapters/codex.json"),
    ),
    (
        "adapters/gemini-cli.json",
        include_str!("../adapters/gemini-cli.json"),
    ),
    (
        "adapters/opencode.json",
        include_str!("../adapters/opencode.json"),
    ),
    (
        "adapters/cursor.json",
        include_str!("../adapters/cursor.json"),
    ),
    (
        "adapters/antigravity.json",
        include_str!("../adapters/antigravity.json"),
    ),
    (
        "adapters/windsurf.json",
        include_str!("../adapters/windsurf.json"),
    ),
];

pub const SHARED_SPECIALIST_SKILLS: &[(&str, &str)] = &[
    (
        "threejs-game-artist",
        include_str!("../core/skills/threejs-game-artist/SKILL.md"),
    ),
    (
        "blender-pipeline",
        include_str!("../core/skills/blender-pipeline/SKILL.md"),
    ),
    (
        "threejs-visual-qa",
        include_str!("../core/skills/threejs-visual-qa/SKILL.md"),
    ),
    (
        "h5-performance",
        include_str!("../core/skills/h5-performance/SKILL.md"),
    ),
    (
        "free-3d-assets",
        include_str!("../core/skills/free-3d-assets/SKILL.md"),
    ),
    (
        "game-audio",
        include_str!("../core/skills/game-audio/SKILL.md"),
    ),
    (
        "game-trees",
        include_str!("../core/skills/game-trees/SKILL.md"),
    ),
    (
        "offline-pwa",
        include_str!("../core/skills/offline-pwa/SKILL.md"),
    ),
    (
        "microsoft-store",
        include_str!("../core/skills/microsoft-store/SKILL.md"),
    ),
    (
        "puzzle-levels",
        include_str!("../core/skills/puzzle-levels/SKILL.md"),
    ),
    (
        "game-video",
        include_str!("../core/skills/game-video/SKILL.md"),
    ),
    (
        "game-shell",
        include_str!("../core/skills/game-shell/SKILL.md"),
    ),
    (
        "asset-packing",
        include_str!("../core/skills/asset-packing/SKILL.md"),
    ),
    (
        "multiplayer-rooms",
        include_str!("../core/skills/multiplayer-rooms/SKILL.md"),
    ),
    (
        "temp-cleanup",
        include_str!("../core/skills/temp-cleanup/SKILL.md"),
    ),
    (
        "web-design",
        include_str!("../core/skills/web-design/SKILL.md"),
    ),
    (
        "game-bots",
        include_str!("../core/skills/game-bots/SKILL.md"),
    ),
    (
        "character-animation",
        include_str!("../core/skills/character-animation/SKILL.md"),
    ),
    (
        "character-outfits",
        include_str!("../core/skills/character-outfits/SKILL.md"),
    ),
    (
        "rhythm-game",
        include_str!("../core/skills/rhythm-game/SKILL.md"),
    ),
    (
        "scene-clarity",
        include_str!("../core/skills/scene-clarity/SKILL.md"),
    ),
    (
        "game-landing-page",
        include_str!("../core/skills/game-landing-page/SKILL.md"),
    ),
    (
        "web-game-gameplay",
        include_str!("../core/skills/web-game-gameplay/SKILL.md"),
    ),
    (
        "stylized-vfx",
        include_str!("../core/skills/stylized-vfx/SKILL.md"),
    ),
    (
        "cloudflare-neon-api",
        include_str!("../core/skills/cloudflare-neon-api/SKILL.md"),
    ),
    (
        "spring-supabase-api",
        include_str!("../core/skills/spring-supabase-api/SKILL.md"),
    ),
];

/// Skill cho phần server: không chép vào project game, đọc bằng `pxh skills show <id>`.
pub const SERVER_SKILLS: &[&str] = &["cloudflare-neon-api", "spring-supabase-api"];
