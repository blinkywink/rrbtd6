//! The boss fight HUD: the game's BossUI prefab (ui/prefabs/BossUI-RushUi.json, script
//! Races.BossUI), shown in a boss event game. UpdateHealthAndShield: the health bar's InnerBar
//! (a horizontal filled Image) at health / maxHealth and BossHpTxt; StarsOn: one star per tier
//! (the current tier's lit). Not drawn yet (docs/dev/BOSSES.md): the skull markers
//! (AbilityMarkersGroup, filled at run time by ShowSkulls), the armour / heat / tail bars,
//! immunity icons, the timers and the panel's animations.
use crate::game::Game;
use crate::uitree::{draw_tree, Ctx, Node, R};
use std::path::Path;

const OBJ: &str = "BossUiPosition/AnimatedContainerBoss/BossObj";

pub(super) struct BossHud {
    tree: Option<Node>,
}

impl BossHud {
    pub fn load(dir: &Path) -> Self {
        let mut tree = Node::load(&dir.join("BossUI-RushUi.json"));
        if let Some(n) = &mut tree {
            for p in ["BossUiPosition/AnimatedContainerBossWait", "BossUiPosition/CtObject", "BossUiPosition/VictoryConditions", "BossUiPosition/LeaderboardsGroup"] {
                n.set_active(p, false);
            }
            for p in ["HeatBar", "DiamondbackTailBar", "HealthGain", "DiamondbackHealthBar", "BossImmunityObject", "DreadbloonArmourBar", "PhayzeArmourBar", "LychArmourBar", "HPBar/RedFlash", "HPBar/CamoIcon", "HPBar/Regrow"] {
                n.set_active(&format!("{OBJ}/{p}"), false);
            }
        }
        BossHud { tree }
    }

    /// Draws the panel over the map while a boss game has a boss out.
    pub fn draw(&mut self, game: &Game, map: R, ctx: &mut Ctx) {
        let Some(n) = &mut self.tree else { return };
        let Some((health, max, tier)) = game.boss_status() else { return };
        if let Some(img) = n.find_mut(&format!("{OBJ}/HPBar/InnerBar")).and_then(|x| x.img.as_mut()) {
            img.fill_amount = if max > 0 { health.max(0) as f32 / max as f32 } else { 0.0 };
        }
        n.set_text(&format!("{OBJ}/BossHpTxt"), &health.max(0).to_string());
        for s in 1..=5 {
            n.set_img_gray(&format!("{OBJ}/StarsOn/Star{s}"), s > tier);
        }
        draw_tree(n, map, ctx);
    }
}
