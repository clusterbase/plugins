//! First-party instructions bundled into the managed and local runtimes.

pub const CLUSTER_APPS: &str =
    include_str!("../plugins/cluster-build/skills/cluster-apps/SKILL.md");
pub const COMMIT: &str = include_str!("../plugins/cluster-build/commands/commit.md");
pub const CREATE_PR: &str = include_str!("../plugins/cluster-build/commands/create-pr.md");
pub const CREATE_REPO: &str = include_str!("../plugins/cluster-build/commands/create-repo.md");
pub const DEPLOY: &str = include_str!("../plugins/clusterbase-cli/commands/deploy.md");
pub const GITHUB_PR_CONTEXT: &str =
    include_str!("../plugins/cluster-build/commands/github-pr-context.md");
pub const PUBLISH: &str = include_str!("../plugins/clusterbase-cli/commands/publish.md");
pub const RESTART: &str = include_str!("../plugins/cluster-build/commands/restart.md");
pub const REVIEW_CHANGES: &str =
    include_str!("../plugins/cluster-build/commands/review-changes.md");
pub const VISUALIZE_DIAGRAM_GUIDE: &str =
    include_str!("../plugins/cluster-build/skills/visualize/reference/diagram.md");
pub const VISUALIZE_NOTE_GUIDE: &str =
    include_str!("../plugins/cluster-build/skills/visualize/reference/note.md");
pub const VISUALIZE_EXPLAINER_GUIDE: &str =
    include_str!("../plugins/cluster-build/skills/visualize/reference/explainer.md");
pub const VISUALIZE: &str = concat!(
    include_str!("../plugins/cluster-build/skills/visualize/SKILL.md"),
    "\n",
    include_str!("../plugins/cluster-build/skills/visualize/reference/diagram.md"),
    "\n",
    include_str!("../plugins/cluster-build/skills/visualize/reference/note.md"),
    "\n",
    include_str!("../plugins/cluster-build/skills/visualize/reference/explainer.md"),
    "\n",
    include_str!("../plugins/cluster-build/skills/visualize/reference/teaching.md"),
);
pub const LOOP: &str = include_str!("../plugins/cluster-build/skills/loop/SKILL.md");
pub const MEGAPLAN: &str = include_str!("../plugins/cluster-build/skills/megaplan/SKILL.md");
pub const MEGAREVIEW: &str = include_str!("../plugins/cluster-build/skills/megareview/SKILL.md");
pub const PLUGIN_MANAGEMENT: &str =
    include_str!("../plugins/cluster-build/skills/plugin-management/SKILL.md");
