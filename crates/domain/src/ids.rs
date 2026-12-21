use uuid::Uuid;

macro_rules! id {
    ($name:ident) => {
        /// A UUIDv7 the client creates, so a retried create lands once.
        /// v7 ids sort in creation order.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Uuid);

        impl $name {
            #[expect(
                clippy::new_without_default,
                reason = "a Default that returns a fresh random id would surprise callers"
            )]
            pub fn new() -> Self {
                Self(Uuid::now_v7())
            }
        }

        impl From<Uuid> for $name {
            fn from(uuid: Uuid) -> Self {
                Self(uuid)
            }
        }

        impl From<$name> for Uuid {
            fn from(id: $name) -> Self {
                id.0
            }
        }
    };
}

id!(ActionId);
id!(LifeAspirationId);
id!(GoalId);
id!(ProjectId);
id!(RoutineId);
id!(DuoCycleId);
id!(TopicId);
id!(NeuroBitId);
id!(PersonId);
id!(InteractionId);
id!(NotableId);
id!(TrackerId);
