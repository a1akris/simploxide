use crate::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiCreateMyAddressResponse {
    /// UserContactLinkCreated: User contact address created.
    #[serde(rename = "userContactLinkCreated")]
    UserContactLinkCreated(Arc<UserContactLinkCreatedResponse>),
}

impl ApiCreateMyAddressResponse {
    pub fn into_inner(self) -> Arc<UserContactLinkCreatedResponse> {
        match self {
            Self::UserContactLinkCreated(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiDeleteMyAddressResponse {
    /// UserContactLinkDeleted: User contact address deleted.
    #[serde(rename = "userContactLinkDeleted")]
    UserContactLinkDeleted(Arc<UserContactLinkDeletedResponse>),
}

impl ApiDeleteMyAddressResponse {
    pub fn into_inner(self) -> Arc<UserContactLinkDeletedResponse> {
        match self {
            Self::UserContactLinkDeleted(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiShowMyAddressResponse {
    /// UserContactLink: User contact address.
    #[serde(rename = "userContactLink")]
    UserContactLink(Arc<UserContactLinkResponse>),
}

impl ApiShowMyAddressResponse {
    pub fn into_inner(self) -> Arc<UserContactLinkResponse> {
        match self {
            Self::UserContactLink(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSetProfileAddressResponse {
    /// UserProfileUpdated: User profile updated.
    #[serde(rename = "userProfileUpdated")]
    UserProfileUpdated(Arc<UserProfileUpdatedResponse>),
    /// UserProfileNoChange: User profile was not changed.
    #[serde(rename = "userProfileNoChange")]
    UserProfileNoChange(Arc<UserProfileNoChangeResponse>),
}

impl ApiSetProfileAddressResponse {
    pub fn user_profile_updated(&self) -> Option<&UserProfileUpdatedResponse> {
        if let Self::UserProfileUpdated(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn user_profile_no_change(&self) -> Option<&UserProfileNoChangeResponse> {
        if let Self::UserProfileNoChange(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSetUserDomainResponse {
    /// UserProfileUpdated: User profile updated.
    #[serde(rename = "userProfileUpdated")]
    UserProfileUpdated(Arc<UserProfileUpdatedResponse>),
    /// UserProfileNoChange: User profile was not changed.
    #[serde(rename = "userProfileNoChange")]
    UserProfileNoChange(Arc<UserProfileNoChangeResponse>),
}

impl ApiSetUserDomainResponse {
    pub fn user_profile_updated(&self) -> Option<&UserProfileUpdatedResponse> {
        if let Self::UserProfileUpdated(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn user_profile_no_change(&self) -> Option<&UserProfileNoChangeResponse> {
        if let Self::UserProfileNoChange(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSetAddressSettingsResponse {
    /// UserContactLinkUpdated: User contact address updated.
    #[serde(rename = "userContactLinkUpdated")]
    UserContactLinkUpdated(Arc<UserContactLinkUpdatedResponse>),
}

impl ApiSetAddressSettingsResponse {
    pub fn into_inner(self) -> Arc<UserContactLinkUpdatedResponse> {
        match self {
            Self::UserContactLinkUpdated(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSendMessagesResponse {
    /// NewChatItems: New messages.
    #[serde(rename = "newChatItems")]
    NewChatItems(Arc<NewChatItemsResponse>),
}

impl ApiSendMessagesResponse {
    pub fn into_inner(self) -> Arc<NewChatItemsResponse> {
        match self {
            Self::NewChatItems(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiUpdateChatItemResponse {
    /// ChatItemUpdated: Message updated.
    #[serde(rename = "chatItemUpdated")]
    ChatItemUpdated(Arc<ChatItemUpdatedResponse>),
    /// ChatItemNotChanged: Message not changed.
    #[serde(rename = "chatItemNotChanged")]
    ChatItemNotChanged(Arc<ChatItemNotChangedResponse>),
}

impl ApiUpdateChatItemResponse {
    pub fn chat_item_updated(&self) -> Option<&ChatItemUpdatedResponse> {
        if let Self::ChatItemUpdated(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn chat_item_not_changed(&self) -> Option<&ChatItemNotChangedResponse> {
        if let Self::ChatItemNotChanged(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiDeleteChatItemResponse {
    /// ChatItemsDeleted: Messages deleted.
    #[serde(rename = "chatItemsDeleted")]
    ChatItemsDeleted(Arc<ChatItemsDeletedResponse>),
}

impl ApiDeleteChatItemResponse {
    pub fn into_inner(self) -> Arc<ChatItemsDeletedResponse> {
        match self {
            Self::ChatItemsDeleted(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiDeleteMemberChatItemResponse {
    /// ChatItemsDeleted: Messages deleted.
    #[serde(rename = "chatItemsDeleted")]
    ChatItemsDeleted(Arc<ChatItemsDeletedResponse>),
}

impl ApiDeleteMemberChatItemResponse {
    pub fn into_inner(self) -> Arc<ChatItemsDeletedResponse> {
        match self {
            Self::ChatItemsDeleted(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiChatItemReactionResponse {
    /// ChatItemReaction: Message reaction.
    #[serde(rename = "chatItemReaction")]
    ChatItemReaction(Arc<ChatItemReactionResponse>),
}

impl ApiChatItemReactionResponse {
    pub fn into_inner(self) -> Arc<ChatItemReactionResponse> {
        match self {
            Self::ChatItemReaction(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiShareMyAddressResponse {
    /// ChatMsgContent: Chat card content that can be sent.
    #[serde(rename = "chatMsgContent")]
    ChatMsgContent(Arc<ChatMsgContentResponse>),
}

impl ApiShareMyAddressResponse {
    pub fn into_inner(self) -> Arc<ChatMsgContentResponse> {
        match self {
            Self::ChatMsgContent(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiShareChatMsgContentResponse {
    /// ChatMsgContent: Chat card content that can be sent.
    #[serde(rename = "chatMsgContent")]
    ChatMsgContent(Arc<ChatMsgContentResponse>),
}

impl ApiShareChatMsgContentResponse {
    pub fn into_inner(self) -> Arc<ChatMsgContentResponse> {
        match self {
            Self::ChatMsgContent(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ReceiveFileResponse {
    /// RcvFileAccepted: File accepted to be received.
    #[serde(rename = "rcvFileAccepted")]
    RcvFileAccepted(Arc<RcvFileAcceptedResponse>),
    /// RcvFileAcceptedSndCancelled: File accepted, but no longer sent.
    #[serde(rename = "rcvFileAcceptedSndCancelled")]
    RcvFileAcceptedSndCancelled(Arc<RcvFileAcceptedSndCancelledResponse>),
}

impl ReceiveFileResponse {
    pub fn rcv_file_accepted(&self) -> Option<&RcvFileAcceptedResponse> {
        if let Self::RcvFileAccepted(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn rcv_file_accepted_snd_cancelled(&self) -> Option<&RcvFileAcceptedSndCancelledResponse> {
        if let Self::RcvFileAcceptedSndCancelled(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum CancelFileResponse {
    /// SndFileCancelled: Cancelled sending file.
    #[serde(rename = "sndFileCancelled")]
    SndFileCancelled(Arc<SndFileCancelledResponse>),
    /// RcvFileCancelled: Cancelled receiving file.
    #[serde(rename = "rcvFileCancelled")]
    RcvFileCancelled(Arc<RcvFileCancelledResponse>),
}

impl CancelFileResponse {
    pub fn snd_file_cancelled(&self) -> Option<&SndFileCancelledResponse> {
        if let Self::SndFileCancelled(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn rcv_file_cancelled(&self) -> Option<&RcvFileCancelledResponse> {
        if let Self::RcvFileCancelled(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiAddMemberResponse {
    /// SentGroupInvitation: Group invitation sent.
    #[serde(rename = "sentGroupInvitation")]
    SentGroupInvitation(Arc<SentGroupInvitationResponse>),
}

impl ApiAddMemberResponse {
    pub fn into_inner(self) -> Arc<SentGroupInvitationResponse> {
        match self {
            Self::SentGroupInvitation(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiAddMemberViaGroupResponse {
    /// SentGroupInvitationViaGroup: Group invitation sent to member of another group.
    #[serde(rename = "sentGroupInvitationViaGroup")]
    SentGroupInvitationViaGroup(Arc<SentGroupInvitationViaGroupResponse>),
}

impl ApiAddMemberViaGroupResponse {
    pub fn into_inner(self) -> Arc<SentGroupInvitationViaGroupResponse> {
        match self {
            Self::SentGroupInvitationViaGroup(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiJoinGroupResponse {
    /// UserAcceptedGroupSent: User accepted group invitation.
    #[serde(rename = "userAcceptedGroupSent")]
    UserAcceptedGroupSent(Arc<UserAcceptedGroupSentResponse>),
}

impl ApiJoinGroupResponse {
    pub fn into_inner(self) -> Arc<UserAcceptedGroupSentResponse> {
        match self {
            Self::UserAcceptedGroupSent(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiAcceptMemberResponse {
    /// MemberAccepted: Member accepted to group.
    #[serde(rename = "memberAccepted")]
    MemberAccepted(Arc<MemberAcceptedResponse>),
}

impl ApiAcceptMemberResponse {
    pub fn into_inner(self) -> Arc<MemberAcceptedResponse> {
        match self {
            Self::MemberAccepted(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiMembersRoleResponse {
    /// MembersRoleUser: Members role changed by user.
    #[serde(rename = "membersRoleUser")]
    MembersRoleUser(Arc<MembersRoleUserResponse>),
}

impl ApiMembersRoleResponse {
    pub fn into_inner(self) -> Arc<MembersRoleUserResponse> {
        match self {
            Self::MembersRoleUser(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiBlockMembersForAllResponse {
    /// MembersBlockedForAllUser: Members blocked for all by admin.
    #[serde(rename = "membersBlockedForAllUser")]
    MembersBlockedForAllUser(Arc<MembersBlockedForAllUserResponse>),
}

impl ApiBlockMembersForAllResponse {
    pub fn into_inner(self) -> Arc<MembersBlockedForAllUserResponse> {
        match self {
            Self::MembersBlockedForAllUser(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiRemoveMembersResponse {
    /// UserDeletedMembers: Members deleted.
    #[serde(rename = "userDeletedMembers")]
    UserDeletedMembers(Arc<UserDeletedMembersResponse>),
}

impl ApiRemoveMembersResponse {
    pub fn into_inner(self) -> Arc<UserDeletedMembersResponse> {
        match self {
            Self::UserDeletedMembers(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiLeaveGroupResponse {
    /// LeftMemberUser: User left group.
    #[serde(rename = "leftMemberUser")]
    LeftMemberUser(Arc<LeftMemberUserResponse>),
}

impl ApiLeaveGroupResponse {
    pub fn into_inner(self) -> Arc<LeftMemberUserResponse> {
        match self {
            Self::LeftMemberUser(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiListMembersResponse {
    /// GroupMembers: Group members.
    #[serde(rename = "groupMembers")]
    GroupMembers(Arc<GroupMembersResponse>),
}

impl ApiListMembersResponse {
    pub fn into_inner(self) -> Arc<GroupMembersResponse> {
        match self {
            Self::GroupMembers(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiCreateMemberContactResponse {
    /// NewMemberContact: Member contact created.
    #[serde(rename = "newMemberContact")]
    NewMemberContact(Arc<NewMemberContactResponse>),
}

impl ApiCreateMemberContactResponse {
    pub fn into_inner(self) -> Arc<NewMemberContactResponse> {
        match self {
            Self::NewMemberContact(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSendMemberContactInvitationResponse {
    /// NewMemberContactSentInv: Member contact invitation sent.
    #[serde(rename = "newMemberContactSentInv")]
    NewMemberContactSentInv(Arc<NewMemberContactSentInvResponse>),
}

impl ApiSendMemberContactInvitationResponse {
    pub fn into_inner(self) -> Arc<NewMemberContactSentInvResponse> {
        match self {
            Self::NewMemberContactSentInv(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiNewGroupResponse {
    /// GroupCreated: Group created.
    #[serde(rename = "groupCreated")]
    GroupCreated(Arc<GroupCreatedResponse>),
}

impl ApiNewGroupResponse {
    pub fn into_inner(self) -> Arc<GroupCreatedResponse> {
        match self {
            Self::GroupCreated(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiNewPublicGroupResponse {
    /// PublicGroupCreated: Public group created.
    #[serde(rename = "publicGroupCreated")]
    PublicGroupCreated(Arc<PublicGroupCreatedResponse>),
    /// PublicGroupCreationFailed: Public group creation failed.
    #[serde(rename = "publicGroupCreationFailed")]
    PublicGroupCreationFailed(Arc<PublicGroupCreationFailedResponse>),
}

impl ApiNewPublicGroupResponse {
    pub fn public_group_created(&self) -> Option<&PublicGroupCreatedResponse> {
        if let Self::PublicGroupCreated(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn public_group_creation_failed(&self) -> Option<&PublicGroupCreationFailedResponse> {
        if let Self::PublicGroupCreationFailed(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiGetGroupRelaysResponse {
    /// GroupRelays: Group relays.
    #[serde(rename = "groupRelays")]
    GroupRelays(Arc<GroupRelaysResponse>),
}

impl ApiGetGroupRelaysResponse {
    pub fn into_inner(self) -> Arc<GroupRelaysResponse> {
        match self {
            Self::GroupRelays(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiAddGroupRelaysResponse {
    /// GroupRelaysAdded: Group relays added.
    #[serde(rename = "groupRelaysAdded")]
    GroupRelaysAdded(Arc<GroupRelaysAddedResponse>),
    /// GroupRelaysAddFailed: Group relays add failed.
    #[serde(rename = "groupRelaysAddFailed")]
    GroupRelaysAddFailed(Arc<GroupRelaysAddFailedResponse>),
}

impl ApiAddGroupRelaysResponse {
    pub fn group_relays_added(&self) -> Option<&GroupRelaysAddedResponse> {
        if let Self::GroupRelaysAdded(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn group_relays_add_failed(&self) -> Option<&GroupRelaysAddFailedResponse> {
        if let Self::GroupRelaysAddFailed(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiAllowRelayGroupResponse {
    /// RelayGroupAllowed: Relay rejection cleared for a channel.
    #[serde(rename = "relayGroupAllowed")]
    RelayGroupAllowed(Arc<RelayGroupAllowedResponse>),
}

impl ApiAllowRelayGroupResponse {
    pub fn into_inner(self) -> Arc<RelayGroupAllowedResponse> {
        match self {
            Self::RelayGroupAllowed(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiUpdateGroupProfileResponse {
    /// GroupUpdated: Group updated.
    #[serde(rename = "groupUpdated")]
    GroupUpdated(Arc<GroupUpdatedResponse>),
}

impl ApiUpdateGroupProfileResponse {
    pub fn into_inner(self) -> Arc<GroupUpdatedResponse> {
        match self {
            Self::GroupUpdated(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiVerifyGroupDomainResponse {
    /// GroupDomainVerified: Group domain verified.
    #[serde(rename = "groupDomainVerified")]
    GroupDomainVerified(Arc<GroupDomainVerifiedResponse>),
}

impl ApiVerifyGroupDomainResponse {
    pub fn into_inner(self) -> Arc<GroupDomainVerifiedResponse> {
        match self {
            Self::GroupDomainVerified(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiCreateGroupLinkResponse {
    /// GroupLinkCreated: Group link created.
    #[serde(rename = "groupLinkCreated")]
    GroupLinkCreated(Arc<GroupLinkCreatedResponse>),
}

impl ApiCreateGroupLinkResponse {
    pub fn into_inner(self) -> Arc<GroupLinkCreatedResponse> {
        match self {
            Self::GroupLinkCreated(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiGroupLinkMemberRoleResponse {
    /// GroupLink: Group link.
    #[serde(rename = "groupLink")]
    GroupLink(Arc<GroupLinkResponse>),
}

impl ApiGroupLinkMemberRoleResponse {
    pub fn into_inner(self) -> Arc<GroupLinkResponse> {
        match self {
            Self::GroupLink(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiDeleteGroupLinkResponse {
    /// GroupLinkDeleted: Group link deleted.
    #[serde(rename = "groupLinkDeleted")]
    GroupLinkDeleted(Arc<GroupLinkDeletedResponse>),
}

impl ApiDeleteGroupLinkResponse {
    pub fn into_inner(self) -> Arc<GroupLinkDeletedResponse> {
        match self {
            Self::GroupLinkDeleted(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiGetGroupLinkResponse {
    /// GroupLink: Group link.
    #[serde(rename = "groupLink")]
    GroupLink(Arc<GroupLinkResponse>),
}

impl ApiGetGroupLinkResponse {
    pub fn into_inner(self) -> Arc<GroupLinkResponse> {
        match self {
            Self::GroupLink(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiAddContactResponse {
    /// Invitation: One-time invitation.
    #[serde(rename = "invitation")]
    Invitation(Arc<InvitationResponse>),
}

impl ApiAddContactResponse {
    pub fn into_inner(self) -> Arc<InvitationResponse> {
        match self {
            Self::Invitation(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiConnectPlanResponse {
    /// ConnectionPlan: Connection link information.
    #[serde(rename = "connectionPlan")]
    ConnectionPlan(Arc<ConnectionPlanResponse>),
}

impl ApiConnectPlanResponse {
    pub fn into_inner(self) -> Arc<ConnectionPlanResponse> {
        match self {
            Self::ConnectionPlan(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiConnectResponse {
    /// SentConfirmation: Confirmation sent to one-time invitation.
    #[serde(rename = "sentConfirmation")]
    SentConfirmation(Arc<SentConfirmationResponse>),
    /// ContactAlreadyExists: Contact already exists.
    #[serde(rename = "contactAlreadyExists")]
    ContactAlreadyExists(Arc<ContactAlreadyExistsResponse>),
    /// SentInvitation: Invitation sent to contact address.
    #[serde(rename = "sentInvitation")]
    SentInvitation(Arc<SentInvitationResponse>),
}

impl ApiConnectResponse {
    pub fn sent_confirmation(&self) -> Option<&SentConfirmationResponse> {
        if let Self::SentConfirmation(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn contact_already_exists(&self) -> Option<&ContactAlreadyExistsResponse> {
        if let Self::ContactAlreadyExists(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn sent_invitation(&self) -> Option<&SentInvitationResponse> {
        if let Self::SentInvitation(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ConnectResponse {
    /// SentConfirmation: Confirmation sent to one-time invitation.
    #[serde(rename = "sentConfirmation")]
    SentConfirmation(Arc<SentConfirmationResponse>),
    /// ContactAlreadyExists: Contact already exists.
    #[serde(rename = "contactAlreadyExists")]
    ContactAlreadyExists(Arc<ContactAlreadyExistsResponse>),
    /// SentInvitation: Invitation sent to contact address.
    #[serde(rename = "sentInvitation")]
    SentInvitation(Arc<SentInvitationResponse>),
    /// ConnectionPlan: Connection link information.
    #[serde(rename = "connectionPlan")]
    ConnectionPlan(Arc<ConnectionPlanResponse>),
    /// SentInvitationToContact: Invitation sent to contact (when connecting via SimpleX name to a known contact address)..
    #[serde(rename = "sentInvitationToContact")]
    SentInvitationToContact(Arc<SentInvitationToContactResponse>),
    /// StartedConnectionToContact: Connection to contact started (when connecting via prepared contact)..
    #[serde(rename = "startedConnectionToContact")]
    StartedConnectionToContact(Arc<StartedConnectionToContactResponse>),
    /// StartedConnectionToGroup: Connection to channel started (when connecting via channel link)..
    #[serde(rename = "startedConnectionToGroup")]
    StartedConnectionToGroup(Arc<StartedConnectionToGroupResponse>),
}

impl ConnectResponse {
    pub fn sent_confirmation(&self) -> Option<&SentConfirmationResponse> {
        if let Self::SentConfirmation(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn contact_already_exists(&self) -> Option<&ContactAlreadyExistsResponse> {
        if let Self::ContactAlreadyExists(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn sent_invitation(&self) -> Option<&SentInvitationResponse> {
        if let Self::SentInvitation(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn connection_plan(&self) -> Option<&ConnectionPlanResponse> {
        if let Self::ConnectionPlan(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn sent_invitation_to_contact(&self) -> Option<&SentInvitationToContactResponse> {
        if let Self::SentInvitationToContact(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn started_connection_to_contact(&self) -> Option<&StartedConnectionToContactResponse> {
        if let Self::StartedConnectionToContact(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn started_connection_to_group(&self) -> Option<&StartedConnectionToGroupResponse> {
        if let Self::StartedConnectionToGroup(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiPrepareContactResponse {
    /// NewPreparedChat: Prepared chat.
    #[serde(rename = "newPreparedChat")]
    NewPreparedChat(Arc<NewPreparedChatResponse>),
}

impl ApiPrepareContactResponse {
    pub fn into_inner(self) -> Arc<NewPreparedChatResponse> {
        match self {
            Self::NewPreparedChat(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiPrepareGroupResponse {
    /// NewPreparedChat: Prepared chat.
    #[serde(rename = "newPreparedChat")]
    NewPreparedChat(Arc<NewPreparedChatResponse>),
}

impl ApiPrepareGroupResponse {
    pub fn into_inner(self) -> Arc<NewPreparedChatResponse> {
        match self {
            Self::NewPreparedChat(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiConnectPreparedContactResponse {
    /// StartedConnectionToContact: Connection to contact started (when connecting via prepared contact)..
    #[serde(rename = "startedConnectionToContact")]
    StartedConnectionToContact(Arc<StartedConnectionToContactResponse>),
    /// ContactAlreadyExists: Contact already exists.
    #[serde(rename = "contactAlreadyExists")]
    ContactAlreadyExists(Arc<ContactAlreadyExistsResponse>),
}

impl ApiConnectPreparedContactResponse {
    pub fn started_connection_to_contact(&self) -> Option<&StartedConnectionToContactResponse> {
        if let Self::StartedConnectionToContact(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn contact_already_exists(&self) -> Option<&ContactAlreadyExistsResponse> {
        if let Self::ContactAlreadyExists(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiConnectPreparedGroupResponse {
    /// StartedConnectionToGroup: Connection to channel started (when connecting via channel link)..
    #[serde(rename = "startedConnectionToGroup")]
    StartedConnectionToGroup(Arc<StartedConnectionToGroupResponse>),
}

impl ApiConnectPreparedGroupResponse {
    pub fn into_inner(self) -> Arc<StartedConnectionToGroupResponse> {
        match self {
            Self::StartedConnectionToGroup(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiConnectContactViaAddressResponse {
    /// SentInvitationToContact: Invitation sent to contact (when connecting via SimpleX name to a known contact address)..
    #[serde(rename = "sentInvitationToContact")]
    SentInvitationToContact(Arc<SentInvitationToContactResponse>),
}

impl ApiConnectContactViaAddressResponse {
    pub fn into_inner(self) -> Arc<SentInvitationToContactResponse> {
        match self {
            Self::SentInvitationToContact(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiAcceptContactResponse {
    /// AcceptingContactRequest: Contact request accepted.
    #[serde(rename = "acceptingContactRequest")]
    AcceptingContactRequest(Arc<AcceptingContactRequestResponse>),
}

impl ApiAcceptContactResponse {
    pub fn into_inner(self) -> Arc<AcceptingContactRequestResponse> {
        match self {
            Self::AcceptingContactRequest(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiRejectContactResponse {
    /// ContactRequestRejected: Contact request rejected.
    #[serde(rename = "contactRequestRejected")]
    ContactRequestRejected(Arc<ContactRequestRejectedResponse>),
}

impl ApiRejectContactResponse {
    pub fn into_inner(self) -> Arc<ContactRequestRejectedResponse> {
        match self {
            Self::ContactRequestRejected(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiListContactsResponse {
    /// ContactsList: Contacts.
    #[serde(rename = "contactsList")]
    ContactsList(Arc<ContactsListResponse>),
}

impl ApiListContactsResponse {
    pub fn into_inner(self) -> Arc<ContactsListResponse> {
        match self {
            Self::ContactsList(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiListGroupsResponse {
    /// GroupsList: Groups.
    #[serde(rename = "groupsList")]
    GroupsList(Arc<GroupsListResponse>),
}

impl ApiListGroupsResponse {
    pub fn into_inner(self) -> Arc<GroupsListResponse> {
        match self {
            Self::GroupsList(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiGetChatsResponse {
    /// ApiChats: Chat previews (paginated). Use this instead of CRContactsList / CRGroupsList when scanning at scale..
    #[serde(rename = "apiChats")]
    ApiChats(Arc<ApiChatsResponse>),
}

impl ApiGetChatsResponse {
    pub fn into_inner(self) -> Arc<ApiChatsResponse> {
        match self {
            Self::ApiChats(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiGetChatResponse {
    /// ApiChat: Chat and messages.
    #[serde(rename = "apiChat")]
    ApiChat(Arc<ApiChatResponse>),
}

impl ApiGetChatResponse {
    pub fn into_inner(self) -> Arc<ApiChatResponse> {
        match self {
            Self::ApiChat(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiChatItemsReadResponse {
    /// ItemsReadForChat: Messages marked as read.
    #[serde(rename = "itemsReadForChat")]
    ItemsReadForChat(Arc<ItemsReadForChatResponse>),
}

impl ApiChatItemsReadResponse {
    pub fn into_inner(self) -> Arc<ItemsReadForChatResponse> {
        match self {
            Self::ItemsReadForChat(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiContactInfoResponse {
    /// ContactInfo: Contact information.
    #[serde(rename = "contactInfo")]
    ContactInfo(Arc<ContactInfoResponse>),
}

impl ApiContactInfoResponse {
    pub fn into_inner(self) -> Arc<ContactInfoResponse> {
        match self {
            Self::ContactInfo(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiGetChatItemInfoResponse {
    /// ChatItemInfo: Message information.
    #[serde(rename = "chatItemInfo")]
    ChatItemInfo(Arc<ChatItemInfoResponse>),
}

impl ApiGetChatItemInfoResponse {
    pub fn into_inner(self) -> Arc<ChatItemInfoResponse> {
        match self {
            Self::ChatItemInfo(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiDeleteChatResponse {
    /// ContactDeleted: Contact deleted.
    #[serde(rename = "contactDeleted")]
    ContactDeleted(Arc<ContactDeletedResponse>),
    /// ContactConnectionDeleted: Connection deleted.
    #[serde(rename = "contactConnectionDeleted")]
    ContactConnectionDeleted(Arc<ContactConnectionDeletedResponse>),
    /// GroupDeletedUser: User deleted group.
    #[serde(rename = "groupDeletedUser")]
    GroupDeletedUser(Arc<GroupDeletedUserResponse>),
}

impl ApiDeleteChatResponse {
    pub fn contact_deleted(&self) -> Option<&ContactDeletedResponse> {
        if let Self::ContactDeleted(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn contact_connection_deleted(&self) -> Option<&ContactConnectionDeletedResponse> {
        if let Self::ContactConnectionDeleted(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn group_deleted_user(&self) -> Option<&GroupDeletedUserResponse> {
        if let Self::GroupDeletedUser(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSetGroupCustomDataResponse {
    /// CmdOk: Ok.
    #[serde(rename = "cmdOk")]
    CmdOk(Arc<CmdOkResponse>),
}

impl ApiSetGroupCustomDataResponse {
    pub fn into_inner(self) -> Arc<CmdOkResponse> {
        match self {
            Self::CmdOk(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSetContactCustomDataResponse {
    /// CmdOk: Ok.
    #[serde(rename = "cmdOk")]
    CmdOk(Arc<CmdOkResponse>),
}

impl ApiSetContactCustomDataResponse {
    pub fn into_inner(self) -> Arc<CmdOkResponse> {
        match self {
            Self::CmdOk(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSetUserAutoAcceptMemberContactsResponse {
    /// CmdOk: Ok.
    #[serde(rename = "cmdOk")]
    CmdOk(Arc<CmdOkResponse>),
}

impl ApiSetUserAutoAcceptMemberContactsResponse {
    pub fn into_inner(self) -> Arc<CmdOkResponse> {
        match self {
            Self::CmdOk(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSetUserAutoAcceptGroupInvitationsResponse {
    /// CmdOk: Ok.
    #[serde(rename = "cmdOk")]
    CmdOk(Arc<CmdOkResponse>),
}

impl ApiSetUserAutoAcceptGroupInvitationsResponse {
    pub fn into_inner(self) -> Arc<CmdOkResponse> {
        match self {
            Self::CmdOk(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ShowActiveUserResponse {
    /// ActiveUser: Active user profile.
    #[serde(rename = "activeUser")]
    ActiveUser(Arc<ActiveUserResponse>),
}

impl ShowActiveUserResponse {
    pub fn into_inner(self) -> Arc<ActiveUserResponse> {
        match self {
            Self::ActiveUser(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum CreateActiveUserResponse {
    /// ActiveUser: Active user profile.
    #[serde(rename = "activeUser")]
    ActiveUser(Arc<ActiveUserResponse>),
}

impl CreateActiveUserResponse {
    pub fn into_inner(self) -> Arc<ActiveUserResponse> {
        match self {
            Self::ActiveUser(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ListUsersResponse {
    /// UsersList: Users.
    #[serde(rename = "usersList")]
    UsersList(Arc<UsersListResponse>),
}

impl ListUsersResponse {
    pub fn into_inner(self) -> Arc<UsersListResponse> {
        match self {
            Self::UsersList(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSetActiveUserResponse {
    /// ActiveUser: Active user profile.
    #[serde(rename = "activeUser")]
    ActiveUser(Arc<ActiveUserResponse>),
}

impl ApiSetActiveUserResponse {
    pub fn into_inner(self) -> Arc<ActiveUserResponse> {
        match self {
            Self::ActiveUser(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiDeleteUserResponse {
    /// CmdOk: Ok.
    #[serde(rename = "cmdOk")]
    CmdOk(Arc<CmdOkResponse>),
}

impl ApiDeleteUserResponse {
    pub fn into_inner(self) -> Arc<CmdOkResponse> {
        match self {
            Self::CmdOk(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiUpdateProfileResponse {
    /// UserProfileUpdated: User profile updated.
    #[serde(rename = "userProfileUpdated")]
    UserProfileUpdated(Arc<UserProfileUpdatedResponse>),
    /// UserProfileNoChange: User profile was not changed.
    #[serde(rename = "userProfileNoChange")]
    UserProfileNoChange(Arc<UserProfileNoChangeResponse>),
}

impl ApiUpdateProfileResponse {
    pub fn user_profile_updated(&self) -> Option<&UserProfileUpdatedResponse> {
        if let Self::UserProfileUpdated(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn user_profile_no_change(&self) -> Option<&UserProfileNoChangeResponse> {
        if let Self::UserProfileNoChange(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSetContactPrefsResponse {
    /// ContactPrefsUpdated: Contact preferences updated.
    #[serde(rename = "contactPrefsUpdated")]
    ContactPrefsUpdated(Arc<ContactPrefsUpdatedResponse>),
}

impl ApiSetContactPrefsResponse {
    pub fn into_inner(self) -> Arc<ContactPrefsUpdatedResponse> {
        match self {
            Self::ContactPrefsUpdated(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSendServiceResponseResponse {
    /// ServiceReplyAccepted: Service reply accepted for delivery. `connectionId` correlates the reply delivery event..
    #[serde(rename = "serviceReplyAccepted")]
    ServiceReplyAccepted(Arc<ServiceReplyAcceptedResponse>),
}

impl ApiSendServiceResponseResponse {
    pub fn into_inner(self) -> Arc<ServiceReplyAcceptedResponse> {
        match self {
            Self::ServiceReplyAccepted(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum StartChatResponse {
    /// ChatStarted: Chat started.
    #[serde(rename = "chatStarted")]
    ChatStarted(Arc<ChatStartedResponse>),
    /// ChatRunning: Chat running.
    #[serde(rename = "chatRunning")]
    ChatRunning(Arc<ChatRunningResponse>),
}

impl StartChatResponse {
    pub fn chat_started(&self) -> Option<&ChatStartedResponse> {
        if let Self::ChatStarted(ret) = self {
            Some(ret)
        } else {
            None
        }
    }

    pub fn chat_running(&self) -> Option<&ChatRunningResponse> {
        if let Self::ChatRunning(ret) = self {
            Some(ret)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiStopChatResponse {
    /// ChatStopped: Chat stopped.
    #[serde(rename = "chatStopped")]
    ChatStopped(Arc<ChatStoppedResponse>),
}

impl ApiStopChatResponse {
    pub fn into_inner(self) -> Arc<ChatStoppedResponse> {
        match self {
            Self::ChatStopped(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiGetNetworkConfigResponse {
    /// NetworkConfig: Network configuration.
    #[serde(rename = "networkConfig")]
    NetworkConfig(Arc<NetworkConfigResponse>),
}

impl ApiGetNetworkConfigResponse {
    pub fn into_inner(self) -> Arc<NetworkConfigResponse> {
        match self {
            Self::NetworkConfig(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiSetNetworkConfigResponse {
    /// CmdOk: Ok.
    #[serde(rename = "cmdOk")]
    CmdOk(Arc<CmdOkResponse>),
}

impl ApiSetNetworkConfigResponse {
    pub fn into_inner(self) -> Arc<CmdOkResponse> {
        match self {
            Self::CmdOk(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ApiGetUserServersResponse {
    /// UserServers: User servers and chat relays, grouped by operator.
    #[serde(rename = "userServers")]
    UserServers(Arc<UserServersResponse>),
}

impl ApiGetUserServersResponse {
    pub fn into_inner(self) -> Arc<UserServersResponse> {
        match self {
            Self::UserServers(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ConnectRemoteCtrlResponse {
    /// RemoteCtrlConnecting: Remote controller is connecting..
    #[serde(rename = "remoteCtrlConnecting")]
    RemoteCtrlConnecting(Arc<RemoteCtrlConnectingResponse>),
}

impl ConnectRemoteCtrlResponse {
    pub fn into_inner(self) -> Arc<RemoteCtrlConnectingResponse> {
        match self {
            Self::RemoteCtrlConnecting(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum VerifyRemoteCtrlSessionResponse {
    /// RemoteCtrlConnected: Remote controller session connected..
    #[serde(rename = "remoteCtrlConnected")]
    RemoteCtrlConnected(Arc<RemoteCtrlConnectedResponse>),
}

impl VerifyRemoteCtrlSessionResponse {
    pub fn into_inner(self) -> Arc<RemoteCtrlConnectedResponse> {
        match self {
            Self::RemoteCtrlConnected(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ChatCmdError {
    #[serde(rename = "chatCmdError")]
    ChatCmdErrorResponse(Arc<ChatCmdErrorResponse>),
}

impl ChatCmdError {
    pub fn into_inner(self) -> Arc<ChatCmdErrorResponse> {
        match self {
            Self::ChatCmdErrorResponse(inner) => inner,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ChatCmdErrorResponse {
    #[serde(rename = "chatError")]
    pub chat_error: Arc<errors::ChatError>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct AcceptingContactRequestResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contact")]
    pub contact: Contact,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ActiveUserResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ApiChatResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chat")]
    pub chat: AChat,

    #[serde(rename = "navInfo", skip_serializing_if = "Option::is_none")]
    pub nav_info: Option<NavigationInfo>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ApiChatsResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chats")]
    pub chats: Vec<AChat>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ChatItemInfoResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chatItem")]
    pub chat_item: AChatItem,

    #[serde(rename = "chatItemInfo")]
    pub chat_item_info: ChatItemInfo,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ChatItemNotChangedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chatItem")]
    pub chat_item: AChatItem,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ChatItemReactionResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "added", default)]
    pub added: bool,

    #[serde(rename = "reaction")]
    pub reaction: ACIReaction,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ChatItemUpdatedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chatItem")]
    pub chat_item: AChatItem,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ChatItemsDeletedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chatItemDeletions")]
    pub chat_item_deletions: Vec<ChatItemDeletion>,

    #[serde(rename = "byUser", default)]
    pub by_user: bool,

    #[serde(rename = "timed", default)]
    pub timed: bool,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ChatMsgContentResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "msgContent")]
    pub msg_content: MsgContent,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ChatRunningResponse {
    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ChatStartedResponse {
    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ChatStoppedResponse {
    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct CmdOkResponse {
    #[serde(rename = "user_", skip_serializing_if = "Option::is_none")]
    pub user: Option<User>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ConnectionPlanResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "connLink")]
    pub conn_link: CreatedConnLink,

    #[serde(rename = "planSimplexName", skip_serializing_if = "Option::is_none")]
    pub plan_simplex_name: Option<SimplexNameInfo>,

    #[serde(rename = "otherSimplexName", skip_serializing_if = "Option::is_none")]
    pub other_simplex_name: Option<SimplexNameInfo>,

    #[serde(rename = "connectionPlan")]
    pub connection_plan: ConnectionPlan,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ContactAlreadyExistsResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contact")]
    pub contact: Contact,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ContactConnectionDeletedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "connection")]
    pub connection: PendingContactConnection,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ContactDeletedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contact")]
    pub contact: Contact,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ContactInfoResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contact")]
    pub contact: Contact,

    #[serde(rename = "connectionStats_", skip_serializing_if = "Option::is_none")]
    pub connection_stats: Option<ConnectionStats>,

    #[serde(rename = "customUserProfile", skip_serializing_if = "Option::is_none")]
    pub custom_user_profile: Option<Profile>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ContactPrefsUpdatedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "fromContact")]
    pub from_contact: Contact,

    #[serde(rename = "toContact")]
    pub to_contact: Contact,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ContactRequestRejectedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contactRequest")]
    pub contact_request: UserContactRequest,

    #[serde(rename = "contact_", skip_serializing_if = "Option::is_none")]
    pub contact: Option<Contact>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ContactsListResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contacts")]
    pub contacts: Vec<Contact>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupCreatedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupDeletedUserResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "msgSigned", default)]
    pub msg_signed: bool,

    #[serde(rename = "localDeletion", default)]
    pub local_deletion: bool,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupDomainVerifiedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(
        rename = "verificationFailure",
        skip_serializing_if = "Option::is_none"
    )]
    pub verification_failure: Option<String>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupLinkCreatedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "groupLink")]
    pub group_link: GroupLink,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupLinkDeletedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupLinkResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "groupLink")]
    pub group_link: GroupLink,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupMembersResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "group")]
    pub group: Group,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupRelaysAddFailedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "addRelayResults")]
    pub add_relay_results: Vec<AddRelayResult>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupRelaysAddedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "groupLink")]
    pub group_link: GroupLink,

    #[serde(rename = "groupRelays")]
    pub group_relays: Vec<GroupRelay>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupRelaysResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "groupRelays")]
    pub group_relays: Vec<GroupRelay>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupUpdatedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "fromGroup")]
    pub from_group: GroupInfo,

    #[serde(rename = "toGroup")]
    pub to_group: GroupInfo,

    #[serde(rename = "member_", skip_serializing_if = "Option::is_none")]
    pub member: Option<GroupMember>,

    #[serde(rename = "msgSigned", default)]
    pub msg_signed: bool,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct GroupsListResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groups")]
    pub groups: Vec<GroupInfo>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct InvitationResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "connLinkInvitation")]
    pub conn_link_invitation: CreatedConnLink,

    #[serde(rename = "connection")]
    pub connection: PendingContactConnection,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ItemsReadForChatResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chatInfo")]
    pub chat_info: ChatInfo,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct LeftMemberUserResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct MemberAcceptedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "member")]
    pub member: GroupMember,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct MembersBlockedForAllUserResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "members")]
    pub members: Vec<GroupMember>,

    #[serde(rename = "blocked", default)]
    pub blocked: bool,

    #[serde(rename = "msgSigned", default)]
    pub msg_signed: bool,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct MembersRoleUserResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "members")]
    pub members: Vec<GroupMember>,

    #[serde(rename = "toRole")]
    pub to_role: GroupMemberRole,

    #[serde(rename = "msgSigned", default)]
    pub msg_signed: bool,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct NetworkConfigResponse {
    #[serde(rename = "networkConfig")]
    pub network_config: NetworkConfig,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct NewChatItemsResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chatItems")]
    pub chat_items: Vec<AChatItem>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct NewMemberContactResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contact")]
    pub contact: Contact,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "member")]
    pub member: GroupMember,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct NewMemberContactSentInvResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contact")]
    pub contact: Contact,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "member")]
    pub member: GroupMember,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct NewPreparedChatResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chat")]
    pub chat: AChat,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct PublicGroupCreatedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "groupLink")]
    pub group_link: GroupLink,

    #[serde(rename = "groupRelays")]
    pub group_relays: Vec<GroupRelay>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct PublicGroupCreationFailedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "addRelayResults")]
    pub add_relay_results: Vec<AddRelayResult>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct RcvFileAcceptedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chatItem")]
    pub chat_item: AChatItem,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct RcvFileAcceptedSndCancelledResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "rcvFileTransfer")]
    pub rcv_file_transfer: RcvFileTransfer,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct RcvFileCancelledResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chatItem_", skip_serializing_if = "Option::is_none")]
    pub chat_item: Option<AChatItem>,

    #[serde(rename = "rcvFileTransfer")]
    pub rcv_file_transfer: RcvFileTransfer,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct RelayGroupAllowedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct RemoteCtrlConnectedResponse {
    #[serde(rename = "remoteCtrl")]
    pub remote_ctrl: RemoteCtrlInfo,

    #[serde(rename = "compression", default)]
    pub compression: bool,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct RemoteCtrlConnectingResponse {
    #[serde(rename = "remoteCtrl_", skip_serializing_if = "Option::is_none")]
    pub remote_ctrl: Option<RemoteCtrlInfo>,

    #[serde(rename = "ctrlAppInfo")]
    pub ctrl_app_info: CtrlAppInfo,

    #[serde(rename = "appVersion")]
    pub app_version: String,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct SentConfirmationResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "connection")]
    pub connection: PendingContactConnection,

    #[serde(rename = "customUserProfile", skip_serializing_if = "Option::is_none")]
    pub custom_user_profile: Option<Profile>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct SentGroupInvitationResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "contact")]
    pub contact: Contact,

    #[serde(rename = "member")]
    pub member: GroupMember,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct SentGroupInvitationViaGroupResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "member")]
    pub member: GroupMember,

    #[serde(rename = "viaGroupInfo")]
    pub via_group_info: GroupInfo,

    #[serde(rename = "viaMember")]
    pub via_member: GroupMember,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct SentInvitationResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "connection")]
    pub connection: PendingContactConnection,

    #[serde(rename = "customUserProfile", skip_serializing_if = "Option::is_none")]
    pub custom_user_profile: Option<Profile>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct SentInvitationToContactResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contact")]
    pub contact: Contact,

    #[serde(rename = "customUserProfile", skip_serializing_if = "Option::is_none")]
    pub custom_user_profile: Option<Profile>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct ServiceReplyAcceptedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "connectionId")]
    pub connection_id: String,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct SndFileCancelledResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "chatItem_", skip_serializing_if = "Option::is_none")]
    pub chat_item: Option<AChatItem>,

    #[serde(rename = "fileTransferMeta")]
    pub file_transfer_meta: FileTransferMeta,

    #[serde(rename = "sndFileTransfers")]
    pub snd_file_transfers: Vec<SndFileTransfer>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct StartedConnectionToContactResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contact")]
    pub contact: Contact,

    #[serde(rename = "customUserProfile", skip_serializing_if = "Option::is_none")]
    pub custom_user_profile: Option<Profile>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct StartedConnectionToGroupResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "customUserProfile", skip_serializing_if = "Option::is_none")]
    pub custom_user_profile: Option<Profile>,

    #[serde(rename = "relayResults")]
    pub relay_results: Vec<RelayConnectionResult>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct UserAcceptedGroupSentResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "hostContact", skip_serializing_if = "Option::is_none")]
    pub host_contact: Option<Contact>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct UserContactLinkCreatedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "connLinkContact")]
    pub conn_link_contact: CreatedConnLink,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct UserContactLinkDeletedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct UserContactLinkResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contactLink")]
    pub contact_link: UserContactLink,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct UserContactLinkUpdatedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "contactLink")]
    pub contact_link: UserContactLink,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct UserDeletedMembersResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "groupInfo")]
    pub group_info: GroupInfo,

    #[serde(rename = "members")]
    pub members: Vec<GroupMember>,

    #[serde(rename = "withMessages", default)]
    pub with_messages: bool,

    #[serde(rename = "msgSigned", default)]
    pub msg_signed: bool,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct UserProfileNoChangeResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct UserProfileUpdatedResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "fromProfile")]
    pub from_profile: Profile,

    #[serde(rename = "toProfile")]
    pub to_profile: Profile,

    #[serde(rename = "updateSummary")]
    pub update_summary: UserProfileUpdateSummary,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct UserServersResponse {
    #[serde(rename = "user")]
    pub user: User,

    #[serde(rename = "userServers")]
    pub user_servers: Vec<UserOperatorServers>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
#[cfg_attr(feature = "bon", builder(on(String, into)))]
pub struct UsersListResponse {
    #[serde(rename = "users")]
    pub users: Vec<UserInfo>,

    #[serde(flatten, skip_serializing_if = "JsonObject::is_null")]
    #[cfg_attr(feature = "bon", builder(default))]
    pub undocumented: JsonObject,
}
