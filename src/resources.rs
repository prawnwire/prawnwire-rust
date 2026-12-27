//! The client and its resources, written once and expanded twice: `define_api!(async)` for the async client and
//! `define_api!(blocking)` for the blocking one. Each expansion needs an `Inner` in scope with a matching
//! `fn execute` and a `fn new(Config) -> Result<Inner>`.

/// One operation: an `async fn` for `async`, a plain `fn` for `blocking`. It builds the request with the
/// function of `ops` and sends it.
macro_rules! method {
    (async; $(#[$meta:meta])* $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty = $op:path;) => {
        $(#[$meta])*
        pub async fn $name(&self $(, $arg: $ty)*) -> $crate::Result<$ret> {
            self.inner.execute($op($($arg),*)?).await
        }
    };
    (blocking; $(#[$meta:meta])* $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty = $op:path;) => {
        $(#[$meta])*
        pub fn $name(&self $(, $arg: $ty)*) -> $crate::Result<$ret> {
            self.inner.execute($op($($arg),*)?)
        }
    };
}

/// A group of operations, with the resources nested inside it as public fields.
macro_rules! resource {
    (
        $mode:tt;
        $(#[$meta:meta])*
        $name:ident [$($(#[$fmeta:meta])* $field:ident: $fty:ident),*] {
            $($(#[$mmeta:meta])* $method:ident($($arg:ident: $ty:ty),*) -> $ret:ty = $op:path;)*
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Debug)]
        pub struct $name {
            inner: ::std::sync::Arc<Inner>,
            $($(#[$fmeta])* pub $field: $fty,)*
        }

        impl $name {
            fn new(inner: ::std::sync::Arc<Inner>) -> Self {
                Self {
                    $($field: $fty::new(::std::sync::Arc::clone(&inner)),)*
                    inner,
                }
            }

            $(method! {
                $mode;
                $(#[$mmeta])*
                $method($($arg: $ty),*) -> $ret = $op;
            })*
        }
    };
}

macro_rules! define_api {
    ($mode:tt) => {
        use $crate::config::{ClientOptions, Config};
        use $crate::types::*;
        use ::serde_json::Value;

        resource! {
            $mode;
            /// The organization's domains. Needs the `domains:read` scope.
            Domains [] {
                /// Lists the organization's domains.
                list() -> Vec<Domain> = $crate::ops::domains_list;
            }
        }

        resource! {
            $mode;
            /// The organization's members. Needs the `members:read` scope.
            Members [] {
                /// Lists the organization's members.
                list() -> Vec<Member> = $crate::ops::members_list;
            }
        }

        resource! {
            $mode;
            /// The public plans. Needs no API key.
            Plans [] {
                /// Lists the plans a customer can choose and the Newsletters tiers. The API caches the
                /// answer for a minute and does not rate limit it.
                list() -> PlanList = $crate::ops::plans_list;
            }
        }

        resource! {
            $mode;
            /// Sending mail and reading what was sent.
            Emails [] {
                /// Sends one message. Needs the `email:send` scope.
                ///
                /// A refusal is an [`Error`](crate::Error) whose code is the API's `ErrorCode`: `300` for an
                /// invalid field, `400` for a sender domain that is not verified, `405` for a spent allowance,
                /// `406` when every recipient is suppressed. The client never retries a send: with no idempotency
                /// key, a retry after a timeout can deliver the mail twice.
                send(message: SendEmail) -> SendResult = $crate::ops::emails_send;
                /// Sends up to 500 messages in one request. Needs the `email:send` scope.
                ///
                /// The result has one element per message, in order. A message the API refuses is
                /// [`BatchResult::Refused`], not an error: the call fails only when the whole request does.
                send_batch(messages: Vec<SendEmail>) -> Vec<BatchResult> = $crate::ops::emails_send_batch;
                /// Lists outbound messages, newest first. Needs the `email:read` scope. Messages are kept
                /// for 30 days, and test sends are never stored.
                list(filters: ListEmails) -> EmailPage = $crate::ops::emails_list;
                /// One message with its bodies and delivery events, by the `message_id` a send returned. Needs
                /// the `email:read` scope. A message that does not exist is HTTP 422 with code `701`.
                get(id: &str) -> EmailDetails = $crate::ops::emails_get;
                /// Sends one message with a template. Needs the `email:send` scope.
                ///
                /// A value the template writes outside any section is required: a model without it is refused with
                /// code `1120`. Template mail is never tracked and sends on the outbound stream only.
                send_with_template(message: SendTemplate) -> SendResult = $crate::ops::emails_send_with_template;
                /// Sends up to 500 template messages in one request. Needs the `email:send` scope. The result has one
                /// element per message, in order, like [`Emails::send_batch`].
                send_batch_with_templates(messages: Vec<SendTemplate>) -> Vec<BatchResult>
                    = $crate::ops::emails_send_batch_with_templates;
            }
        }

        resource! {
            $mode;
            /// Addresses the organization will not send to.
            Suppressions [] {
                /// Lists suppressed addresses. Needs the `email:read` scope. Not paged: every match is
                /// returned.
                list(filters: ListSuppressions) -> Vec<Suppression> = $crate::ops::suppressions_list;
                /// Suppresses addresses by hand, up to 50. Needs the `email:send` scope. An address that is
                /// already suppressed answers `Suppressed` and keeps its reason; an invalid one answers `Failed`
                /// and the rest are still processed.
                create(addresses: impl Into<Addresses>) -> Vec<SuppressionResult> = $crate::ops::suppressions_create;
                /// Reactivates addresses, up to 50. Needs the `email:send` scope. A valid address answers
                /// `Deleted` even if it was not suppressed.
                delete(addresses: impl Into<Addresses>) -> Vec<SuppressionResult> = $crate::ops::suppressions_delete;
                /// How long hard bounces stay suppressed.
                settings(stream: &str) -> Value = $crate::ops_generic::suppressions_settings;
                /// Lift hard bounces after a number of days, or keep them.
                update_settings(stream: &str, body: Value) -> Value = $crate::ops_generic::suppressions_update_settings;
            }
        }

        resource! {
            $mode;
            /// Newsletter contacts. Needs an organization with Newsletters turned on.
            Contacts [] {
                /// Creates or updates a contact, found by email. Needs the `contacts:write` scope.
                ///
                /// A contact that unsubscribed, bounced or complained is never resubscribed: the call fails with
                /// code `1241` and changes nothing.
                upsert(contact: ContactUpsert) -> UpsertResult = $crate::ops::contacts_upsert;
                /// Lists contacts, or looks one up by email. Needs the `contacts:read` scope.
                list(filters: ListContacts) -> ContactPage = $crate::ops::contacts_list;
                /// The newest subscribers or the most recent leavers. Needs the `contacts:read` scope.
                recent(recent: RecentContacts) -> Vec<Contact> = $crate::ops::contacts_recent;
                /// One contact, by id. Needs the `contacts:read` scope. A missing contact is code `1240`.
                get(contact_id: &str) -> Contact = $crate::ops::contacts_get;
                /// Adds a tag to a contact, found by email. Needs the `contacts:write` scope. The contact must
                /// be subscribed.
                add_tag(email: &str, tag: &str) -> Contact = $crate::ops::contacts_add_tag;
                /// Removes a tag from a contact, found by email. Needs the `contacts:write` scope.
                remove_tag(email: &str, tag: &str) -> Contact = $crate::ops::contacts_remove_tag;
                /// Create or update up to 1,000 contacts.
                batch(contacts: Vec<Value>) -> Value = $crate::ops_generic::contacts_batch;
                /// Delete a contact.
                delete(body: Value) -> Value = $crate::ops_generic::contacts_delete;
                /// Whether a contact is kept from newsletter mail, and why.
                suppression(query: Value) -> Value = $crate::ops_generic::contacts_suppression;
                /// Subscribe a bounced contact again.
                suppression_remove(body: Value) -> Value = $crate::ops_generic::contacts_suppression_remove;
                /// Adds a tag to a contact, found by your own user id. Needs the `contacts:write` scope.
                add_tag_for_user(user_id: &str, tag: &str) -> Contact = $crate::ops::contacts_add_tag_for_user;
                /// Removes a tag from a contact, found by your own user id. Needs the `contacts:write` scope.
                remove_tag_for_user(user_id: &str, tag: &str) -> Contact = $crate::ops::contacts_remove_tag_for_user;
            }
        }

        resource! {
            $mode;
            /// The organization's contact lists. Needs the `contacts:read` scope and Newsletters turned on.
            Lists [] {
                /// Lists the contact lists.
                list() -> Vec<ContactList> = $crate::ops::lists_list;
                /// Create a list.
                create(body: Value) -> Value = $crate::ops_generic::lists_create;
                /// A list with its settings.
                get(list_id: &str) -> Value = $crate::ops_generic::lists_get;
                /// Change a list.
                update(list_id: &str, body: Value) -> Value = $crate::ops_generic::lists_update;
                /// Delete a list; its contacts stay.
                delete(list_id: &str) -> Value = $crate::ops_generic::lists_delete;
                /// Give a list its own footer, or null for the default.
                set_footer(list_id: &str, body: Value) -> Value = $crate::ops_generic::lists_set_footer;
            }
        }

        resource! {
            $mode;
            /// The organization's contact fields. Needs the `contacts:read` scope and Newsletters turned on.
            Fields [] {
                /// Lists the contact fields.
                list() -> Vec<ContactField> = $crate::ops::fields_list;
                /// Create a contact field.
                create(body: Value) -> Value = $crate::ops_generic::fields_create;
                /// Delete a contact field.
                delete(key: &str) -> Value = $crate::ops_generic::fields_delete;
            }
        }

        resource! {
            $mode;
            /// The tags in use. Needs the `contacts:read` scope and Newsletters turned on.
            Tags [] {
                /// Lists every tag in use with its count.
                list() -> Vec<TagCount> = $crate::ops::tags_list;
            }
        }

        resource! {
            $mode;
            /// Newsletter hooks. Needs the `contacts:write` scope and Newsletters turned on.
            Hooks [] {
                /// Subscribes an https address to one Newsletters event. The secret that signs its deliveries is
                /// in this answer only.
                create(event: HookEvent, target_url: &str) -> Hook = $crate::ops::hooks_create;
                /// Deletes a hook and its pending deliveries.
                delete(hook_id: &str) -> () = $crate::ops::hooks_delete;
            }
        }

        resource! {
            $mode;
            /// The messages of an agent mailbox. Needs the `agent_mailboxes` scope.
            MailboxMessages [] {
                /// Lists what arrived in the Inbox and Junk folders, newest arrival first. A listing looks at
                /// the newest 1,000 messages of each folder. Fails with code `mailbox_not_ready` while the
                /// mailbox is still being created.
                list(address: &str, filters: ListMessages) -> MessagePage = $crate::ops::messages_list;
                /// One message in full. A message that does not exist, or that an inbound rule hides, is code
                /// `not_found`.
                get(address: &str, id: &str) -> Message = $crate::ops::messages_get;
                /// Sends from a kept mailbox, or replies in a thread. The API answers 202: the mailbox accepted
                /// the message, which is not proof it arrived. The client never retries a send.
                ///
                /// Refusals have string codes: `daily_cap`, `thread_cap`, `allowance`, `paused`, `receive_only`,
                /// `loop_guard`, `recipient_blocked`, `recipient_not_allowed`.
                send(address: &str, message: OutgoingMessage) -> SendReceipt = $crate::ops::messages_send;
                /// Downloads an attachment's bytes, up to 25 MB.
                download_attachment(address: &str, id: &str, attachment_id: &str) -> AttachmentDownload
                    = $crate::ops::messages_download_attachment;
                /// Moves a message to another folder. The answer has the message's new id; the old one stops
                /// working.
                move_to(address: &str, id: &str, folder: Folder) -> Moved = $crate::ops::messages_move;
                /// Adds and removes labels in one call. The message id does not change.
                set_labels(address: &str, id: &str, changes: LabelChanges) -> Labels = $crate::ops::messages_set_labels;
            }
        }

        resource! {
            $mode;
            /// The conversations of an agent mailbox. Needs the `agent_mailboxes` scope.
            MailboxThreads [] {
                /// Lists conversations, newest activity first. They include the messages the mailbox sent.
                list(address: &str, page: Page) -> ThreadPage = $crate::ops::threads_list;
                /// One conversation with its messages, oldest first.
                get(address: &str, thread_id: &str) -> Thread = $crate::ops::threads_get;
            }
        }

        resource! {
            $mode;
            /// Agent mailboxes: addresses an AI agent or a test runner can read and, when kept, send from.
            /// Needs the `agent_mailboxes` scope, or `agent_mailboxes:all` for every mailbox of the organization.
            AgentMailboxes [
                /// The messages of a mailbox.
                messages: MailboxMessages,
                /// The conversations of a mailbox.
                threads: MailboxThreads
            ] {
                /// Creates a kept or throwaway mailbox, and a mailbox key if asked.
                create(mailbox: CreateMailbox) -> CreatedMailbox = $crate::ops::agent_mailboxes_create;
                /// Lists the mailboxes the key may use, newest first.
                list(page: Page) -> MailboxPage = $crate::ops::agent_mailboxes_list;
                /// One mailbox. A mailbox that does not exist, or that another key created, is code `not_found`.
                get(address: &str) -> Mailbox = $crate::ops::agent_mailboxes_get;
                /// Renames a mailbox, or moves a throwaway mailbox's expiry.
                update(address: &str, changes: MailboxChanges) -> Mailbox = $crate::ops::agent_mailboxes_update;
                /// Queues the deletion of a mailbox and its mail. Its mailbox keys stop working at once.
                delete(address: &str) -> Mailbox = $crate::ops::agent_mailboxes_delete;
                /// Makes a `pwmk_` key that opens only this mailbox. A mailbox holds 10 live keys.
                create_key(address: &str, options: KeyOptions) -> MailboxKey = $crate::ops::agent_mailboxes_create_key;
                /// A mailbox's caps, pause switch and rules.
                get_policy(address: &str) -> Policy = $crate::ops::agent_mailboxes_get_policy;
                /// Changes the caps, the loop guard setting or the pause switch. Whatever is not set stays as it is.
                update_policy(address: &str, changes: PolicyChanges) -> Policy = $crate::ops::agent_mailboxes_update_policy;
                /// Replaces the allow and block lists you pass; a list you leave out is kept.
                replace_rules(address: &str, rules: RulesUpdate) -> Policy = $crate::ops::agent_mailboxes_replace_rules;
            }
        }

        resource! {
            $mode;
            /// Webhook endpoints for agent mailbox events. Needs the `agent_mailboxes` scope.
            AgentWebhooks [] {
                /// Adds an endpoint. The secret that signs its deliveries is in this answer only. An organization
                /// holds at most 10 endpoints.
                create(webhook: CreateWebhook) -> CreatedWebhook = $crate::ops::agent_webhooks_create;
                /// Lists the endpoints the key may use. Secrets are never listed.
                list() -> Vec<Webhook> = $crate::ops::agent_webhooks_list;
                /// One endpoint.
                get(id: &str) -> Webhook = $crate::ops::agent_webhooks_get;
                /// Deletes an endpoint with its delivery log.
                delete(id: &str) -> () = $crate::ops::agent_webhooks_delete;
                /// An endpoint's deliveries, newest first.
                deliveries(id: &str, page: ListDeliveries) -> DeliveryPage = $crate::ops::agent_webhooks_deliveries;
                /// Queues a `webhook.test` delivery.
                test(id: &str) -> Delivery = $crate::ops::agent_webhooks_test;
                /// Queues the same event for delivery again.
                resend(id: &str, delivery_id: &str) -> Delivery = $crate::ops::agent_webhooks_resend;
            }
        }

        resource! {
            $mode;
            /// Your own templates, for sending with [`Emails::send_with_template`]. Needs the `templates` scope.
            Templates [] {
                /// List templates.
                list(query: Value) -> Value = $crate::ops_generic::templates_list;
                /// Create a template.
                create(body: Value) -> Value = $crate::ops_generic::templates_create;
                /// Validate template content.
                validate(body: Value) -> Value = $crate::ops_generic::templates_validate;
                /// Counts for a template.
                stats(template_id_or_alias: &str) -> Value = $crate::ops_generic::templates_stats;
                /// Get a template.
                get(template_id_or_alias: &str) -> Value = $crate::ops_generic::templates_get;
                /// Edit a template.
                edit(template_id_or_alias: &str, body: Value) -> Value = $crate::ops_generic::templates_edit;
                /// Delete a template.
                delete(template_id_or_alias: &str) -> Value = $crate::ops_generic::templates_delete;
            }
        }

        resource! {
            $mode;
            /// Events about your contacts. They start flows and show in a contact's history.
            Events [] {
                /// Send an event about a contact.
                send(event: Value) -> Value = $crate::ops_generic::events_send;
                /// Record up to 1,000 events.
                batch(events: Vec<Value>) -> Value = $crate::ops_generic::events_batch;
                /// List event names.
                names() -> Value = $crate::ops_generic::events_names;
                /// Declare an event name and its property types.
                declare(body: Value) -> Value = $crate::ops_generic::events_declare;
            }
        }

        resource! {
            $mode;
            /// Saved segments of a list.
            Segments [] {
                /// A list's segments.
                list(query: Value) -> Value = $crate::ops_generic::segments_list;
                /// Save a segment.
                create(body: Value) -> Value = $crate::ops_generic::segments_create;
                /// Count who criteria match, before saving.
                count(body: Value) -> Value = $crate::ops_generic::segments_count;
                /// Change a segment.
                update(segment_id: &str, body: Value) -> Value = $crate::ops_generic::segments_update;
                /// Delete a segment no campaign, flow or goal uses.
                delete(segment_id: &str) -> Value = $crate::ops_generic::segments_delete;
            }
        }

        resource! {
            $mode;
            /// Signup forms.
            Forms [] {
                /// Signup forms, each with its address.
                list() -> Value = $crate::ops_generic::forms_list;
                /// Create a signup form.
                create(body: Value) -> Value = $crate::ops_generic::forms_create;
                /// Change a signup form.
                update(form_id: &str, body: Value) -> Value = $crate::ops_generic::forms_update;
                /// Delete a signup form.
                delete(form_id: &str) -> Value = $crate::ops_generic::forms_delete;
            }
        }

        resource! {
            $mode;
            /// Goals a campaign is measured against.
            Goals [] {
                /// Goals.
                list() -> Value = $crate::ops_generic::goals_list;
                /// Create a goal.
                create(body: Value) -> Value = $crate::ops_generic::goals_create;
                /// Change a goal.
                update(goal_id: &str, body: Value) -> Value = $crate::ops_generic::goals_update;
                /// Delete a goal.
                delete(goal_id: &str) -> Value = $crate::ops_generic::goals_delete;
            }
        }

        resource! {
            $mode;
            /// Folders for campaigns, flows and components.
            Folders [] {
                /// Folders of a kind.
                list(query: Value) -> Value = $crate::ops_generic::folders_list;
                /// Create a folder.
                create(body: Value) -> Value = $crate::ops_generic::folders_create;
                /// Rename a folder.
                rename(folder_id: &str, body: Value) -> Value = $crate::ops_generic::folders_rename;
                /// Delete a folder; its items stay.
                delete(folder_id: &str) -> Value = $crate::ops_generic::folders_delete;
                /// Move an item into a folder, or out.
                move_to(body: Value) -> Value = $crate::ops_generic::folders_move;
            }
        }

        resource! {
            $mode;
            /// Newsletter campaigns.
            Campaigns [] {
                /// List campaigns, newest first.
                list(query: Value) -> Value = $crate::ops_generic::campaigns_list;
                /// Create a draft.
                create(body: Value) -> Value = $crate::ops_generic::campaigns_create;
                /// A campaign with its body.
                get(campaign_id: &str) -> Value = $crate::ops_generic::campaigns_get;
                /// Edit a draft, naming the revision it edits.
                update(campaign_id: &str, body: Value) -> Value = $crate::ops_generic::campaigns_update;
                /// Copy a campaign into a new draft.
                duplicate(campaign_id: &str) -> Value = $crate::ops_generic::campaigns_duplicate;
                /// Send a draft to its checks.
                submit(campaign_id: &str, body: Value) -> Value = $crate::ops_generic::campaigns_submit;
                /// Send a draft to its checks, to start at a set time.
                schedule(campaign_id: &str, body: Value) -> Value = $crate::ops_generic::campaigns_schedule;
                /// Pause a scheduled or sending campaign.
                pause(campaign_id: &str) -> Value = $crate::ops_generic::campaigns_pause;
                /// Continue a campaign you paused.
                resume(campaign_id: &str) -> Value = $crate::ops_generic::campaigns_resume;
                /// Stop a campaign for good.
                cancel(campaign_id: &str) -> Value = $crate::ops_generic::campaigns_cancel;
                /// Where a campaign stands and how it did.
                report(campaign_id: &str) -> Value = $crate::ops_generic::campaigns_report;
                /// Attach a goal to a campaign before it sends, or detach it.
                attach_goal(campaign_id: &str, body: Value) -> Value = $crate::ops_generic::campaigns_attach_goal;
            }
        }

        resource! {
            $mode;
            /// Automated flows.
            Flows [] {
                /// List flows.
                list(query: Value) -> Value = $crate::ops_generic::flows_list;
                /// Create a flow, off.
                create(body: Value) -> Value = $crate::ops_generic::flows_create;
                /// A flow with its steps and each email's sends.
                get(flow_id: &str) -> Value = $crate::ops_generic::flows_get;
                /// Edit a flow, naming the revision it edits.
                update(flow_id: &str, body: Value) -> Value = $crate::ops_generic::flows_update;
                /// Copy a flow, off.
                duplicate(flow_id: &str) -> Value = $crate::ops_generic::flows_duplicate;
                /// Turn a flow on.
                turn_on(flow_id: &str) -> Value = $crate::ops_generic::flows_turn_on;
                /// Turn a flow off.
                turn_off(flow_id: &str) -> Value = $crate::ops_generic::flows_turn_off;
                /// Pause a flow, keeping every run where it is.
                pause(flow_id: &str) -> Value = $crate::ops_generic::flows_pause;
                /// Resume a paused flow.
                resume(flow_id: &str) -> Value = $crate::ops_generic::flows_resume;
                /// End every run of a flow.
                stop(flow_id: &str) -> Value = $crate::ops_generic::flows_stop;
                /// Add contacts who already match.
                backfill(flow_id: &str, body: Value) -> Value = $crate::ops_generic::flows_backfill;
                /// Runs, each step's results and each split test's lanes.
                report(flow_id: &str) -> Value = $crate::ops_generic::flows_report;
            }
        }

        resource! {
            $mode;
            /// Render, check and test an email before it goes out.
            Newsletters [] {
                /// Render an email as one reader gets it.
                render(body: Value) -> Value = $crate::ops_generic::newsletters_render;
                /// Run the pre-send checks.
                check(body: Value) -> Value = $crate::ops_generic::newsletters_check;
                /// Send a test copy of a campaign to the team.
                test(body: Value) -> Value = $crate::ops_generic::newsletters_test;
            }
        }

        resource! {
            $mode;
            /// Email themes.
            Themes [] {
                /// List themes.
                list() -> Value = $crate::ops_generic::themes_list;
                /// Create a theme.
                create(body: Value) -> Value = $crate::ops_generic::themes_create;
                /// Change a theme and restyle the emails built with it.
                update(theme_id: &str, body: Value) -> Value = $crate::ops_generic::themes_update;
                /// Delete a theme.
                delete(theme_id: &str) -> Value = $crate::ops_generic::themes_delete;
                /// Make a theme the one new emails start with.
                set_default(theme_id: &str) -> Value = $crate::ops_generic::themes_set_default;
            }
        }

        resource! {
            $mode;
            /// Reusable blocks for emails.
            Components [] {
                /// List components.
                list(query: Value) -> Value = $crate::ops_generic::components_list;
                /// Create a component.
                create(body: Value) -> Value = $crate::ops_generic::components_create;
                /// A component and where it is used.
                get(component_id: &str) -> Value = $crate::ops_generic::components_get;
                /// Change a component and its unedited copies.
                update(component_id: &str, body: Value) -> Value = $crate::ops_generic::components_update;
                /// Delete a component.
                delete(component_id: &str) -> Value = $crate::ops_generic::components_delete;
            }
        }

        resource! {
            $mode;
            /// Email footers.
            Footers [] {
                /// List footers.
                list() -> Value = $crate::ops_generic::footers_list;
                /// Create a footer.
                create(body: Value) -> Value = $crate::ops_generic::footers_create;
                /// Change a footer and the emails that use it.
                update(footer_id: &str, body: Value) -> Value = $crate::ops_generic::footers_update;
                /// Delete a footer.
                delete(footer_id: &str) -> Value = $crate::ops_generic::footers_delete;
                /// Make a footer the organization's default.
                set_default(footer_id: &str) -> Value = $crate::ops_generic::footers_set_default;
            }
        }

        resource! {
            $mode;
            /// Images for emails.
            Assets [] {
                /// Page the image library, newest first.
                list(query: Value) -> Value = $crate::ops_generic::assets_list;
                /// Upload an image, prepared for email.
                upload(body: Value) -> Value = $crate::ops_generic::assets_upload;
                /// Change an image's name or alt text.
                update(asset_id: &str, body: Value) -> Value = $crate::ops_generic::assets_update;
                /// Remove an image from the library.
                delete(asset_id: &str) -> Value = $crate::ops_generic::assets_delete;
            }
        }

        resource! {
            $mode;
            /// The addresses a list can send from.
            SendingAddresses [] {
                /// The addresses Prawnwire sends from.
                list() -> Value = $crate::ops_generic::sending_addresses_list;
            }
        }

        /// The Prawnwire client. It is cheap to clone and safe to share between threads.
        ///
        /// The API key never shows up in its `Debug` output.
        #[derive(Clone)]
        pub struct Prawnwire {
            inner: ::std::sync::Arc<Inner>,
            /// The organization's domains.
            pub domains: Domains,
            /// The organization's members.
            pub members: Members,
            /// The public plans.
            pub plans: Plans,
            /// Sending mail and reading what was sent.
            pub emails: Emails,
            /// Suppressed addresses.
            pub suppressions: Suppressions,
            /// Newsletter contacts.
            pub contacts: Contacts,
            /// Newsletter contact lists.
            pub lists: Lists,
            /// Newsletter contact fields.
            pub fields: Fields,
            /// Newsletter tags.
            pub tags: Tags,
            /// Newsletter hooks.
            pub hooks: Hooks,
            /// Agent mailboxes, with their messages and threads.
            pub agent_mailboxes: AgentMailboxes,
            /// Webhook endpoints for agent mailbox events.
            pub agent_webhooks: AgentWebhooks,
            /// Your own templates.
            pub templates: Templates,
            /// Events about your contacts.
            pub events: Events,
            /// Saved segments.
            pub segments: Segments,
            /// Signup forms.
            pub forms: Forms,
            /// Campaign goals.
            pub goals: Goals,
            /// Folders.
            pub folders: Folders,
            /// Newsletter campaigns.
            pub campaigns: Campaigns,
            /// Automated flows.
            pub flows: Flows,
            /// Render, check and test an email.
            pub newsletters: Newsletters,
            /// Email themes.
            pub themes: Themes,
            /// Email components.
            pub components: Components,
            /// Email footers.
            pub footers: Footers,
            /// Images for emails.
            pub assets: Assets,
            /// Sending addresses.
            pub sending_addresses: SendingAddresses,
        }

        impl Prawnwire {
            /// A client for this API key (`pw_live_...` or `pw_test_...`). The key is trimmed.
            ///
            /// Fails with the code `missing_api_key` when the key is empty, before any request.
            pub fn new(api_key: impl AsRef<str>) -> $crate::Result<Self> {
                Self::with_options(Some(api_key.as_ref()), ClientOptions::new())
            }

            /// A client for the key in the `PRAWNWIRE_API_KEY` environment variable.
            pub fn from_env() -> $crate::Result<Self> {
                Self::with_options(None, ClientOptions::new())
            }

            /// A client with options. Without a key it reads the `PRAWNWIRE_API_KEY` environment variable; a key
            /// passed here wins over it.
            pub fn with_options(api_key: Option<&str>, options: ClientOptions) -> $crate::Result<Self> {
                let inner = ::std::sync::Arc::new(Inner::new(Config::resolve(api_key, options)?)?);
                Ok(Self {
                    domains: Domains::new(::std::sync::Arc::clone(&inner)),
                    members: Members::new(::std::sync::Arc::clone(&inner)),
                    plans: Plans::new(::std::sync::Arc::clone(&inner)),
                    emails: Emails::new(::std::sync::Arc::clone(&inner)),
                    suppressions: Suppressions::new(::std::sync::Arc::clone(&inner)),
                    contacts: Contacts::new(::std::sync::Arc::clone(&inner)),
                    lists: Lists::new(::std::sync::Arc::clone(&inner)),
                    fields: Fields::new(::std::sync::Arc::clone(&inner)),
                    tags: Tags::new(::std::sync::Arc::clone(&inner)),
                    hooks: Hooks::new(::std::sync::Arc::clone(&inner)),
                    agent_mailboxes: AgentMailboxes::new(::std::sync::Arc::clone(&inner)),
                    agent_webhooks: AgentWebhooks::new(::std::sync::Arc::clone(&inner)),
                    templates: Templates::new(::std::sync::Arc::clone(&inner)),
                    events: Events::new(::std::sync::Arc::clone(&inner)),
                    segments: Segments::new(::std::sync::Arc::clone(&inner)),
                    forms: Forms::new(::std::sync::Arc::clone(&inner)),
                    goals: Goals::new(::std::sync::Arc::clone(&inner)),
                    folders: Folders::new(::std::sync::Arc::clone(&inner)),
                    campaigns: Campaigns::new(::std::sync::Arc::clone(&inner)),
                    flows: Flows::new(::std::sync::Arc::clone(&inner)),
                    newsletters: Newsletters::new(::std::sync::Arc::clone(&inner)),
                    themes: Themes::new(::std::sync::Arc::clone(&inner)),
                    components: Components::new(::std::sync::Arc::clone(&inner)),
                    footers: Footers::new(::std::sync::Arc::clone(&inner)),
                    assets: Assets::new(::std::sync::Arc::clone(&inner)),
                    sending_addresses: SendingAddresses::new(::std::sync::Arc::clone(&inner)),
                    inner,
                })
            }

            method! {
                $mode;
                /// The organization and the key the request is authenticated as. Any active key may call it;
                /// it needs no scope.
                me() -> Me = $crate::ops::me;
            }
        }

        impl ::std::fmt::Debug for Prawnwire {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.debug_struct("Prawnwire").field("inner", &self.inner).finish_non_exhaustive()
            }
        }
    };
}
