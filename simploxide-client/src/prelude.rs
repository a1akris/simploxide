//! Re-exports everything that is needed to send commands, match events and destructure responses

pub use crate::{
    ClientApi as _, OrBreak as _, SkipBadResponse as _,
    bot::{Accept, AcceptMode, BotName, BotProfileSettings, BotSettings},
    client_api::*,
    commands::*,
    dispatcher::skip_bad_responses,
    est_size::EstSize as _,
    events::*,
    ext::{
        ClientApiExt as _, DeleteMode, FileSourceExt as _, FilterChatItems as _, GroupLinkExt as _,
        Notify, Reaction,
    },
    id::*,
    messages::*,
    preferences,
    preview::ImagePreview,
    remote::{CtrlError, CtrlHandle},
    responses::*,
    types::{
        AddressSettings, CIContent, CIDeleteMode, CIFile, ChatBotCommand, ChatDeleteMode, ChatInfo,
        ChatPeerType, ChatRef, ChatType, ComposedMessage, CreatedConnLink, CryptoFile,
        CryptoFileArgs, FeatureAllowed, GroupInfo, GroupMember, GroupMemberRole, GroupProfile,
        GroupRelay, JsonObject, MsgContent, MsgReaction, NewUser, Preferences, Profile,
        SimplePreference, UpdatedMessage, User, UserInfo,
    },
};

pub use std::ops::ControlFlow;
