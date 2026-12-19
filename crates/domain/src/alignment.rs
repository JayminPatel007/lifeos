use std::collections::HashMap;

use crate::{
    Activity, Goal, GoalStatus, LifeAspiration, Project, ProjectHealth, ProjectId, Routine,
};

/// How many open Actions link to each Project. A Project with none has no entry.
pub type OpenActionCounts = HashMap<ProjectId, u32>;

#[derive(Debug, Clone)]
pub struct AspirationDashboard {
    pub aspiration: LifeAspiration,
    /// The aspiration's Goals by target date, then creation order.
    pub goals: Vec<GoalSection>,
    /// True when the aspiration is Active and none of its Goals is Active.
    pub needs_active_goal: bool,
}

/// One Goal on the dashboard with its Projects and Routines.
#[derive(Debug, Clone)]
pub struct GoalSection {
    pub goal: Goal,
    /// By target date, then creation order, each with its health.
    pub projects: Vec<(Project, ProjectHealth)>,
    /// In creation order.
    pub routines: Vec<Routine>,
}

impl AspirationDashboard {
    /// Goals of other aspirations, and Projects and Routines of Goals not
    /// shown, are left out.
    pub fn build(
        aspiration: LifeAspiration,
        goals: impl IntoIterator<Item = Goal>,
        projects: impl IntoIterator<Item = Project>,
        routines: impl IntoIterator<Item = Routine>,
        open_actions: &OpenActionCounts,
    ) -> Self {
        let mut goals: Vec<GoalSection> = goals
            .into_iter()
            .filter(|goal| goal.aspiration() == aspiration.id())
            .map(|goal| GoalSection {
                goal,
                projects: Vec::new(),
                routines: Vec::new(),
            })
            .collect();
        goals.sort_by_key(|section| (section.goal.target(), section.goal.id()));
        for project in projects {
            if let Some(section) = goals
                .iter_mut()
                .find(|section| section.goal.id() == project.goal())
            {
                let open = open_actions.get(&project.id()).copied().unwrap_or(0);
                let health = project.health(open);
                section.projects.push((project, health));
            }
        }
        for routine in routines {
            if let Some(section) = goals
                .iter_mut()
                .find(|section| section.goal.id() == routine.goal())
            {
                section.routines.push(routine);
            }
        }
        for section in &mut goals {
            section
                .projects
                .sort_by_key(|(project, _)| (project.target(), project.id()));
            section.routines.sort_by_key(Routine::id);
        }
        let needs_active_goal = aspiration.activity() == Activity::Active
            && !goals
                .iter()
                .any(|section| section.goal.status() == GoalStatus::Active);
        Self {
            aspiration,
            goals,
            needs_active_goal,
        }
    }
}
