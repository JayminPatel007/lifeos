use crate::{Activity, Goal, GoalStatus, LifeAspiration, Project};

#[derive(Debug, Clone)]
pub struct AspirationDashboard {
    pub aspiration: LifeAspiration,
    /// The aspiration's Goals by target date, then creation order. Each holds
    /// its Projects in the same order.
    pub goals: Vec<(Goal, Vec<Project>)>,
    /// True when the aspiration is Active and none of its Goals is Active.
    pub needs_active_goal: bool,
}

impl AspirationDashboard {
    /// Goals of other aspirations, and Projects of Goals not shown, are left out.
    pub fn build(
        aspiration: LifeAspiration,
        goals: impl IntoIterator<Item = Goal>,
        projects: impl IntoIterator<Item = Project>,
    ) -> Self {
        let mut goals: Vec<(Goal, Vec<Project>)> = goals
            .into_iter()
            .filter(|goal| goal.aspiration() == aspiration.id())
            .map(|goal| (goal, Vec::new()))
            .collect();
        goals.sort_by_key(|(goal, _)| (goal.target(), goal.id()));
        for project in projects {
            if let Some((_, list)) = goals
                .iter_mut()
                .find(|(goal, _)| goal.id() == project.goal())
            {
                list.push(project);
            }
        }
        for (_, list) in &mut goals {
            list.sort_by_key(|project| (project.target(), project.id()));
        }
        let needs_active_goal = aspiration.activity() == Activity::Active
            && !goals
                .iter()
                .any(|(goal, _)| goal.status() == GoalStatus::Active);
        Self {
            aspiration,
            goals,
            needs_active_goal,
        }
    }
}
