//! Enumerations of the API. Each keeps a value it does not know as `Other(text)`, so a value the API adds later
//! does not break an older client.

/// Defines an enum of strings of the API, with `Other(String)` for any value not listed.
macro_rules! string_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum $name {
            $(
                #[doc = concat!("`", $text, "`")]
                $variant,
            )+
            /// A value this version of the client does not know, kept as the API wrote it.
            Other(String),
        }

        impl $name {
            /// The text the API uses for this value.
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $text,)+
                    Self::Other(text) => text,
                }
            }
        }

        impl From<&str> for $name {
            fn from(text: &str) -> Self {
                match text {
                    $($text => Self::$variant,)+
                    other => Self::Other(other.to_owned()),
                }
            }
        }

        impl From<String> for $name {
            fn from(text: String) -> Self {
                Self::from(text.as_str())
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                <String as ::serde::Deserialize>::deserialize(deserializer).map(Self::from)
            }
        }
    };
}

string_enum! {
    /// Which stream a message goes through.
    MessageStream {
        Outbound => "outbound",
        Broadcast => "broadcast",
    }
}

string_enum! {
    /// The state of an outbound message, or a filter on it. `Processed` is an alias of `Sent` in a filter.
    EmailStatus {
        Queued => "Queued",
        Sent => "Sent",
        Processed => "Processed",
        Failed => "Failed",
    }
}

string_enum! {
    /// What happened to a message.
    EmailEventType {
        Queued => "Queued",
        Sent => "Sent",
        Delivered => "Delivered",
        Deferred => "Deferred",
        Bounced => "Bounced",
        Suppressed => "Suppressed",
        Failed => "Failed",
        SpamComplaint => "SpamComplaint",
        SubscriptionChange => "SubscriptionChange",
    }
}

string_enum! {
    /// Why an address is suppressed.
    SuppressionReason {
        HardBounce => "HardBounce",
        ManualSuppression => "ManualSuppression",
    }
}

string_enum! {
    /// Who suppressed an address.
    SuppressionOrigin {
        Recipient => "Recipient",
        Customer => "Customer",
        Admin => "Admin",
    }
}

string_enum! {
    /// The outcome for one address of a suppression request.
    SuppressionStatus {
        Suppressed => "Suppressed",
        Deleted => "Deleted",
        Failed => "Failed",
    }
}

string_enum! {
    /// Whether a sending domain is verified.
    DomainStatus {
        Pending => "pending",
        Verified => "verified",
    }
}

string_enum! {
    /// A member's role in the organization.
    MemberRole {
        Admin => "admin",
        Member => "member",
    }
}

string_enum! {
    /// Where a newsletter contact stands.
    ContactStatus {
        Subscribed => "subscribed",
        Unsubscribed => "unsubscribed",
        Bounced => "bounced",
        Complained => "complained",
    }
}

string_enum! {
    /// How a contact's consent was recorded.
    ConsentSource {
        Import => "import",
        Form => "form",
        Manual => "manual",
        Api => "api",
        Store => "store",
    }
}

string_enum! {
    /// The type of a contact field.
    FieldType {
        Text => "text",
        Number => "number",
        Date => "date",
    }
}

string_enum! {
    /// Which recent contacts to list.
    ContactEvent {
        Subscribed => "subscribed",
        Unsubscribed => "unsubscribed",
    }
}

string_enum! {
    /// A newsletter event a hook can listen to.
    HookEvent {
        Subscribed => "subscribed",
        Unsubscribed => "unsubscribed",
        TagAdded => "tag_added",
        TagRemoved => "tag_removed",
        ConsentChanged => "consent_changed",
        StatusChanged => "status_changed",
        Sent => "sent",
        Bounced => "bounced",
        Complained => "complained",
        Clicked => "clicked",
        Opened => "opened",
    }
}

string_enum! {
    /// Whether an agent mailbox is kept or deletes itself.
    MailboxKind {
        Kept => "kept",
        Throwaway => "throwaway",
    }
}

string_enum! {
    /// Where an agent mailbox is in its life.
    MailboxStatus {
        Creating => "creating",
        Ready => "ready",
        Deleting => "deleting",
        Failed => "failed",
    }
}

string_enum! {
    /// What a mailbox key may do.
    MailboxAccess {
        Read => "read",
        Draft => "draft",
        Act => "act",
    }
}

string_enum! {
    /// A folder of an agent mailbox.
    Folder {
        Inbox => "inbox",
        Junk => "junk",
        Sent => "sent",
        Archive => "archive",
        Trash => "trash",
    }
}

string_enum! {
    /// An event an agent webhook endpoint can listen to.
    WebhookEvent {
        MessageReceived => "agent.message.received",
        MessageDelivered => "agent.message.delivered",
        MessageBounced => "agent.message.bounced",
        MessageComplaint => "agent.message.complaint",
    }
}

string_enum! {
    /// Which mailboxes an agent webhook endpoint hears about.
    WebhookScope {
        Own => "own",
        All => "all",
    }
}

string_enum! {
    /// Where a webhook delivery stands.
    DeliveryStatus {
        Pending => "pending",
        Delivered => "delivered",
        Failed => "failed",
    }
}
