//! Provides [`ClientApiExt`] with type-safe wrappers over raw [`ClientApi`]

use simploxide_api_types::{
    AChatItem, AddressSettings, CIDeleteMode, CIFile, ChatDeleteMode, ChatItem, ChatListQuery,
    ChatPagination, Contact, ContactShortLinkData, CreatedConnLink, CryptoFile, GroupInfo,
    GroupMember, GroupMemberRole, GroupProfile, GroupShortLinkData, JsonObject, LinkOwnerSig,
    MsgContent, MsgContentTag, MsgReaction, NetworkConfig, NewUser, PaginationByTime,
    PlanResolveMode, Preferences, Profile, UpdatedMessage, UserInfo,
    client_api::{BadResponseError, ClientApi, ClientApiError as _, ExtractResponse as _},
    commands::{
        ApiAddContact, ApiBlockMembersForAll, ApiChatItemReaction, ApiConnectContactViaAddress,
        ApiConnectPlan, ApiConnectPreparedContact, ApiConnectPreparedGroup, ApiCreateMyAddress,
        ApiGetChat, ApiGetChats, ApiListGroups, ApiNewGroup, ApiNewPublicGroup, ApiPrepareContact,
        ApiPrepareGroup, ApiRejectContact, ApiRemoveMembers, ApiSendMemberContactInvitation,
        ApiSetAddressSettings, ApiSetContactCustomData, ApiSetGroupCustomData,
        ApiSetProfileAddress, ApiSetUserAutoAcceptGroupInvitations,
        ApiSetUserAutoAcceptMemberContacts, ApiSetUserDomain, ApiUpdateChatItem, Connect,
        ReceiveFile,
    },
    responses::{
        AcceptingContactRequestResponse, ActiveUserResponse, ApiAddGroupRelaysResponse,
        ApiChatResponse, ApiChatsResponse, ApiConnectPreparedContactResponse,
        ApiDeleteChatResponse, ApiNewPublicGroupResponse, ApiSetProfileAddressResponse,
        ApiSetUserDomainResponse, ApiUpdateChatItemResponse, ApiUpdateProfileResponse,
        CancelFileResponse, ChatItemInfoResponse, ChatItemReactionResponse,
        ChatItemsDeletedResponse, ChatMsgContentResponse, CmdOkResponse, ConnectResponse,
        ConnectionPlanResponse, ContactInfoResponse, ContactPrefsUpdatedResponse,
        ContactRequestRejectedResponse, GroupCreatedResponse, GroupDomainVerifiedResponse,
        GroupLinkCreatedResponse, GroupLinkDeletedResponse, GroupLinkResponse, GroupRelaysResponse,
        GroupUpdatedResponse, InvitationResponse, ItemsReadForChatResponse, LeftMemberUserResponse,
        MemberAcceptedResponse, MembersBlockedForAllUserResponse, MembersRoleUserResponse,
        NetworkConfigResponse, NewMemberContactResponse, NewMemberContactSentInvResponse,
        NewPreparedChatResponse, ReceiveFileResponse, RelayGroupAllowedResponse,
        SentGroupInvitationResponse, SentGroupInvitationViaGroupResponse,
        SentInvitationToContactResponse, ServiceReplyAcceptedResponse,
        StartedConnectionToGroupResponse, UserAcceptedGroupSentResponse,
        UserContactLinkCreatedResponse, UserContactLinkDeletedResponse, UserContactLinkResponse,
        UserContactLinkUpdatedResponse, UserDeletedMembersResponse, UserServersResponse,
    },
};

use std::{pin::Pin, sync::Arc};

use crate::{
    id::{
        ChatId, ContactId, ContactRequestId, FileId, GroupId, MemberId, MessageId, RelayId, UserId,
    },
    messages::{MessageBuilder, MessageLike, MulticastBuilder},
    util,
};

pub type InitiateConnectionResponse<C> = Result<ConnectResponse, <C as ClientApi>::Error>;

pub type AcceptContactResponse<C> =
    Result<Arc<AcceptingContactRequestResponse>, <C as ClientApi>::Error>;
pub type RejectContactResponse<C> =
    Result<Arc<ContactRequestRejectedResponse>, <C as ClientApi>::Error>;

pub type RejectFileResponse<C> = Result<CancelFileResponse, <C as ClientApi>::Error>;

pub type ContactsResponse<C> = Result<Vec<Contact>, <C as ClientApi>::Error>;
pub type SetContactPreferencesResponse<C> =
    Result<Arc<ContactPrefsUpdatedResponse>, <C as ClientApi>::Error>;
pub type GroupsResponse<C> = Result<Vec<GroupInfo>, <C as ClientApi>::Error>;

pub type CreateInvitationLinkResponse<C> = Result<Arc<InvitationResponse>, <C as ClientApi>::Error>;
pub type CreateAddressResponse<C> =
    Result<Arc<UserContactLinkCreatedResponse>, <C as ClientApi>::Error>;
pub type CreateGroupLinkResult<C> = Result<Arc<GroupLinkCreatedResponse>, <C as ClientApi>::Error>;
pub type GroupLinkResult<C> = Result<Arc<GroupLinkResponse>, <C as ClientApi>::Error>;
pub type DeleteGroupLinkResult<C> = Result<Arc<GroupLinkDeletedResponse>, <C as ClientApi>::Error>;

pub type ShowAddressResponse<C> = Result<Arc<UserContactLinkResponse>, <C as ClientApi>::Error>;
pub type ConfigureAddressResponse<C> =
    Result<Arc<UserContactLinkUpdatedResponse>, <C as ClientApi>::Error>;
pub type SetProfileAddressResponse<C> =
    Result<ApiSetProfileAddressResponse, <C as ClientApi>::Error>;
pub type DeleteAddressResponse<C> =
    Result<Arc<UserContactLinkDeletedResponse>, <C as ClientApi>::Error>;

pub type UpdateProfileResponse<C> = Result<ApiUpdateProfileResponse, <C as ClientApi>::Error>;
pub type ConnectionPlanResult<C> = Result<Arc<ConnectionPlanResponse>, <C as ClientApi>::Error>;

pub type DeleteChatResponse<C> = Result<ApiDeleteChatResponse, <C as ClientApi>::Error>;
pub type DeleteMessageResponse<C> = Result<Arc<ChatItemsDeletedResponse>, <C as ClientApi>::Error>;

pub type UpdateMessageReactionsResponse<C> =
    Vec<Result<Arc<ChatItemReactionResponse>, <C as ClientApi>::Error>>;
pub type UpdateMessageResponse<C> = Result<ApiUpdateChatItemResponse, <C as ClientApi>::Error>;

pub type NewUserResponse<C> = Result<Arc<ActiveUserResponse>, <C as ClientApi>::Error>;
pub type UsersResponse<C> = Result<Vec<UserInfo>, <C as ClientApi>::Error>;

pub type CreateGroupResponse<C> = Result<Arc<GroupCreatedResponse>, <C as ClientApi>::Error>;
pub type CreatePublicGroupResponse<C> = Result<ApiNewPublicGroupResponse, <C as ClientApi>::Error>;
pub type JoinGroupResponse<C> = Result<Arc<UserAcceptedGroupSentResponse>, <C as ClientApi>::Error>;
pub type LeaveGroupResponse<C> = Result<Arc<LeftMemberUserResponse>, <C as ClientApi>::Error>;
pub type AddMemberResponse<C> = Result<Arc<SentGroupInvitationResponse>, <C as ClientApi>::Error>;
pub type SetAutoAcceptMemberContactsResponse<C> =
    Result<Arc<CmdOkResponse>, <C as ClientApi>::Error>;
pub type AcceptMemberResponse<C> = Result<Arc<MemberAcceptedResponse>, <C as ClientApi>::Error>;
pub type SetMembersRoleResponse<C> = Result<Arc<MembersRoleUserResponse>, <C as ClientApi>::Error>;
pub type BlockMembersResponse<C> =
    Result<Arc<MembersBlockedForAllUserResponse>, <C as ClientApi>::Error>;
pub type RemoveMembersResponse<C> =
    Result<Arc<UserDeletedMembersResponse>, <C as ClientApi>::Error>;
pub type ListMembersResponse<C> = Result<Vec<GroupMember>, <C as ClientApi>::Error>;
pub type UpdateGroupProfileResponse<C> = Result<Arc<GroupUpdatedResponse>, <C as ClientApi>::Error>;

pub type SetContactCustomDataResponse<C> = Result<Arc<CmdOkResponse>, <C as ClientApi>::Error>;
pub type SetGroupCustomDataResponse<C> = Result<Arc<CmdOkResponse>, <C as ClientApi>::Error>;

pub type GetGroupRelaysResponse<C> = Result<Arc<GroupRelaysResponse>, <C as ClientApi>::Error>;
pub type AddGroupRelaysResponse<C> = Result<ApiAddGroupRelaysResponse, <C as ClientApi>::Error>;
pub type AllowRelayGroupsResponse<C> =
    Result<Arc<RelayGroupAllowedResponse>, <C as ClientApi>::Error>;

pub type DefaultRelaysResponse<C> = Result<Vec<RelayId>, <C as ClientApi>::Error>;

pub type GetChatsResponse<C> = Result<Arc<ApiChatsResponse>, <C as ClientApi>::Error>;

pub type ShareContentResponse<C> = Result<Arc<ChatMsgContentResponse>, <C as ClientApi>::Error>;
pub type VerifyGroupDomainResponse<C> =
    Result<Arc<GroupDomainVerifiedResponse>, <C as ClientApi>::Error>;
pub type SetAutoAcceptGroupInvitationsResponse<C> =
    Result<Arc<CmdOkResponse>, <C as ClientApi>::Error>;
pub type SendServiceResponseResult<C> =
    Result<Arc<ServiceReplyAcceptedResponse>, <C as ClientApi>::Error>;

pub type SetUserDomainResponse<C> = Result<ApiSetUserDomainResponse, <C as ClientApi>::Error>;

pub type AddMemberViaGroupResponse<C> =
    Result<Arc<SentGroupInvitationViaGroupResponse>, <C as ClientApi>::Error>;

pub type CreateMemberContactResponse<C> =
    Result<Arc<NewMemberContactResponse>, <C as ClientApi>::Error>;
pub type SendMemberContactInvitationResponse<C> =
    Result<Arc<NewMemberContactSentInvResponse>, <C as ClientApi>::Error>;

pub type PrepareContactResponse<C> = Result<Arc<NewPreparedChatResponse>, <C as ClientApi>::Error>;
pub type PrepareGroupResponse<C> = Result<Arc<NewPreparedChatResponse>, <C as ClientApi>::Error>;

pub type ConnectPreparedContactResponse<C> =
    Result<ApiConnectPreparedContactResponse, <C as ClientApi>::Error>;
pub type ConnectPreparedGroupResponse<C> =
    Result<Arc<StartedConnectionToGroupResponse>, <C as ClientApi>::Error>;
pub type ConnectContactViaAddressResponse<C> =
    Result<Arc<SentInvitationToContactResponse>, <C as ClientApi>::Error>;

pub type GetChatResponse<C> = Result<Arc<ApiChatResponse>, <C as ClientApi>::Error>;
pub type MarkMessagesReadResponse<C> =
    Result<Arc<ItemsReadForChatResponse>, <C as ClientApi>::Error>;
pub type ContactInfoResult<C> = Result<Arc<ContactInfoResponse>, <C as ClientApi>::Error>;
pub type GetMessageInfoResponse<C> = Result<Arc<ChatItemInfoResponse>, <C as ClientApi>::Error>;

pub type NetworkConfigResult<C> = Result<Arc<NetworkConfigResponse>, <C as ClientApi>::Error>;
pub type SetNetworkConfigResponse<C> = Result<Arc<CmdOkResponse>, <C as ClientApi>::Error>;
pub type GetUserServersResponse<C> = Result<Arc<UserServersResponse>, <C as ClientApi>::Error>;

pub trait ClientApiExt: ClientApi {
    fn users(&self) -> impl Future<Output = UsersResponse<Self>>;

    fn contacts<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = ContactsResponse<Self>>;

    fn groups<UID: Into<UserId>>(&self, user_id: UID)
    -> impl Future<Output = GroupsResponse<Self>>;

    fn accept_contact<CRID: Into<ContactRequestId>>(
        &self,
        contact_request_id: CRID,
    ) -> impl Future<Output = AcceptContactResponse<Self>>;

    fn reject_contact<CRID: Into<ContactRequestId>>(
        &self,
        contact_request_id: CRID,
        notify: Notify,
    ) -> impl Future<Output = RejectContactResponse<Self>>;

    /// Like [ClientApi::create_active_user] but ensures that user is created even if the name
    /// contains disallowed in SimpleX-Chat UTF-8 characters. The [NewUser] struct gets cloned when
    /// performing the original request
    fn new_user(&self, user: NewUser) -> impl Future<Output = NewUserResponse<Self>>;

    /// Returns a powerful awaitable [MessageBuilder] type. Check its docs to learn how to build
    /// any message kind ergonomically
    fn send_message<CID: Into<ChatId>, M: MessageLike>(
        &self,
        chat_id: CID,
        msg: M,
    ) -> MessageBuilder<'_, Self, M::Kind>;

    /// Deliver the same message to multiple recepients
    fn multicast_message<I, M>(
        &self,
        chat_ids: I,
        msg: M,
    ) -> MulticastBuilder<'_, I, Self, M::Kind>
    where
        I: IntoIterator<Item = ChatId>,
        M: MessageLike;

    fn update_message<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
        new_content: MsgContent,
    ) -> impl Future<Output = UpdateMessageResponse<Self>>;

    fn batch_delete_messages<CID: Into<ChatId>, I: IntoIterator<Item = MessageId>>(
        &self,
        chat_id: CID,
        message_ids: I,
        mode: CIDeleteMode,
    ) -> impl Future<Output = DeleteMessageResponse<Self>>;

    fn delete_message<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
        mode: CIDeleteMode,
    ) -> impl Future<Output = DeleteMessageResponse<Self>> {
        self.batch_delete_messages(chat_id, std::iter::once(message_id.into()), mode)
    }

    fn batch_message_reactions<
        CID: Into<ChatId>,
        MID: Into<MessageId>,
        I: IntoIterator<Item = Reaction>,
    >(
        &self,
        chat_id: CID,
        message_id: MID,
        reactions: I,
    ) -> impl Future<Output = UpdateMessageReactionsResponse<Self>>;

    fn update_message_reaction<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
        reaction: Reaction,
    ) -> impl Future<Output = UpdateMessageReactionsResponse<Self>> {
        self.batch_message_reactions(chat_id, message_id, std::iter::once(reaction))
    }

    fn accept_file<FID: Into<FileId>>(&self, file_id: FID) -> AcceptFileBuilder<'_, Self>;

    fn reject_file<FID: Into<FileId>>(
        &self,
        file_id: FID,
    ) -> impl Future<Output = RejectFileResponse<Self>>;

    fn initiate_connection(
        &self,
        link: impl Into<String>,
    ) -> impl Future<Output = InitiateConnectionResponse<Self>>;

    fn delete_chat<CID: Into<ChatId>>(
        &self,
        chat_id: CID,
        mode: DeleteMode,
    ) -> impl Future<Output = DeleteChatResponse<Self>>;

    fn add_member<GID: Into<GroupId>, CID: Into<ContactId>>(
        &self,
        group_id: GID,
        contact_id: CID,
        role: GroupMemberRole,
    ) -> impl Future<Output = AddMemberResponse<Self>>;

    fn join_group<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = JoinGroupResponse<Self>>;

    fn accept_member<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
        role: GroupMemberRole,
    ) -> impl Future<Output = AcceptMemberResponse<Self>>;

    fn set_members_role<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
        role: GroupMemberRole,
    ) -> impl Future<Output = SetMembersRoleResponse<Self>>;

    fn set_member_role<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
        role: GroupMemberRole,
    ) -> impl Future<Output = SetMembersRoleResponse<Self>> {
        self.set_members_role(group_id, std::iter::once(member_id.into()), role)
    }

    fn block_members_for_all<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = BlockMembersResponse<Self>>;

    fn unblock_members_for_all<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = BlockMembersResponse<Self>>;

    fn block_member_for_all<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
    ) -> impl Future<Output = BlockMembersResponse<Self>> {
        self.block_members_for_all(group_id, std::iter::once(member_id.into()))
    }

    fn unblock_member_for_all<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
    ) -> impl Future<Output = BlockMembersResponse<Self>> {
        self.unblock_members_for_all(group_id, std::iter::once(member_id.into()))
    }

    fn remove_members<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = RemoveMembersResponse<Self>>;

    fn remove_members_with_messages<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = RemoveMembersResponse<Self>>;

    fn remove_member<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
    ) -> impl Future<Output = RemoveMembersResponse<Self>> {
        self.remove_members(group_id, std::iter::once(member_id.into()))
    }

    fn remove_member_with_messages<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
    ) -> impl Future<Output = RemoveMembersResponse<Self>> {
        self.remove_members_with_messages(group_id, std::iter::once(member_id.into()))
    }

    fn leave_group<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = LeaveGroupResponse<Self>>;

    fn list_members<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = ListMembersResponse<Self>>;

    fn moderate_messages<GID: Into<GroupId>, I: IntoIterator<Item = MessageId>>(
        &self,
        group_id: GID,
        message_ids: I,
    ) -> impl Future<Output = DeleteMessageResponse<Self>>;

    fn moderate_message<GID: Into<GroupId>, MID: Into<MessageId>>(
        &self,
        group_id: GID,
        message_id: MID,
    ) -> impl Future<Output = DeleteMessageResponse<Self>> {
        self.moderate_messages(group_id, std::iter::once(message_id.into()))
    }

    fn update_group_profile<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        profile: GroupProfile,
    ) -> impl Future<Output = UpdateGroupProfileResponse<Self>>;

    fn set_group_custom_data<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        data: Option<JsonObject>,
    ) -> impl Future<Output = SetGroupCustomDataResponse<Self>>;

    fn set_contact_custom_data<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
        data: Option<JsonObject>,
    ) -> impl Future<Output = SetContactCustomDataResponse<Self>>;

    fn create_group_link<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        role: GroupMemberRole,
    ) -> impl Future<Output = CreateGroupLinkResult<Self>>;

    fn set_group_link_role<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        role: GroupMemberRole,
    ) -> impl Future<Output = GroupLinkResult<Self>>;

    fn delete_group_link<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = DeleteGroupLinkResult<Self>>;

    fn get_group_link<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = GroupLinkResult<Self>>;

    fn get_group_relays<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = GetGroupRelaysResponse<Self>>;

    fn add_group_relays<GID: Into<GroupId>, I: IntoIterator<Item = RelayId>>(
        &self,
        group_id: GID,
        relay_ids: I,
    ) -> impl Future<Output = AddGroupRelaysResponse<Self>>;

    fn add_group_relay<GID: Into<GroupId>, RID: Into<RelayId>>(
        &self,
        group_id: GID,
        relay_id: RID,
    ) -> impl Future<Output = AddGroupRelaysResponse<Self>> {
        self.add_group_relays(group_id, std::iter::once(relay_id.into()))
    }

    fn allow_replay_group<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = AllowRelayGroupsResponse<Self>>;

    fn default_relays(&self) -> impl Future<Output = DefaultRelaysResponse<Self>>;

    fn create_invitation_link<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = CreateInvitationLinkResponse<Self>>;

    fn create_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = CreateAddressResponse<Self>>;

    fn show_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = ShowAddressResponse<Self>>;

    fn configure_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
        settings: AddressSettings,
    ) -> impl Future<Output = ConfigureAddressResponse<Self>>;

    fn publish_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = SetProfileAddressResponse<Self>>;

    fn hide_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = SetProfileAddressResponse<Self>>;

    fn delete_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = DeleteAddressResponse<Self>>;

    fn update_profile<UID: Into<UserId>>(
        &self,
        user_id: UID,
        profile: Profile,
    ) -> impl Future<Output = UpdateProfileResponse<Self>>;

    fn set_contact_prefs<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
        preferences: Preferences,
    ) -> impl Future<Output = SetContactPreferencesResponse<Self>>;

    fn connection_plan<UID: Into<UserId>>(
        &self,
        user_id: UID,
        target: impl Into<String>,
    ) -> impl Future<Output = ConnectionPlanResult<Self>>;

    fn connection_plan_full<UID: Into<UserId>>(
        &self,
        user_id: UID,
        target: impl Into<String>,
        resolve_mode: PlanResolveMode,
        link_owner_sig: Option<LinkOwnerSig>,
    ) -> impl Future<Output = ConnectionPlanResult<Self>>;

    fn create_group<UID: Into<UserId>>(
        &self,
        user_id: UID,
        profile: GroupProfile,
    ) -> impl Future<Output = CreateGroupResponse<Self>>;

    fn create_public_group<UID: Into<UserId>, I: IntoIterator<Item = RelayId>>(
        &self,
        user_id: UID,
        relay_ids: I,
        profile: GroupProfile,
    ) -> impl Future<Output = CreatePublicGroupResponse<Self>>;

    fn set_auto_accept_member_contacts<UID: Into<UserId>>(
        &self,
        user_id: UID,
        on: bool,
    ) -> impl Future<Output = SetAutoAcceptMemberContactsResponse<Self>>;

    fn get_chats<UID: Into<UserId>>(
        &self,
        user_id: UID,
        query: ChatListQuery,
        pagination: Option<PaginationByTime>,
    ) -> impl Future<Output = GetChatsResponse<Self>>;

    fn share_address<CID: Into<ChatId>>(
        &self,
        to: CID,
    ) -> impl Future<Output = ShareContentResponse<Self>>;

    fn share_chat_content<SRC: Into<ChatId>, DST: Into<ChatId>>(
        &self,
        from: SRC,
        to: DST,
    ) -> impl Future<Output = ShareContentResponse<Self>>;

    fn verify_group_domain<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = VerifyGroupDomainResponse<Self>>;

    fn set_auto_accept_group_invitations<UID: Into<UserId>>(
        &self,
        user_id: UID,
        on: bool,
    ) -> impl Future<Output = SetAutoAcceptGroupInvitationsResponse<Self>>;

    fn send_service_response<UID: Into<UserId>>(
        &self,
        user_id: UID,
        request_id: String,
        response_data: JsonObject,
    ) -> impl Future<Output = SendServiceResponseResult<Self>>;

    fn set_user_domain<UID: Into<UserId>>(
        &self,
        user_id: UID,
        domain: Option<String>,
    ) -> impl Future<Output = SetUserDomainResponse<Self>>;

    fn add_member_via_group<GID: Into<GroupId>, VGID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        via_group_id: VGID,
        member_id: MID,
        role: GroupMemberRole,
    ) -> impl Future<Output = AddMemberViaGroupResponse<Self>>;

    fn create_member_contact<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
    ) -> impl Future<Output = CreateMemberContactResponse<Self>>;

    fn send_member_contact_invitation<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
        msg: Option<MsgContent>,
    ) -> impl Future<Output = SendMemberContactInvitationResponse<Self>>;

    fn prepare_contact<UID: Into<UserId>>(
        &self,
        user_id: UID,
        conn_link: CreatedConnLink,
        contact_data: ContactShortLinkData,
    ) -> impl Future<Output = PrepareContactResponse<Self>>;

    fn prepare_group<UID: Into<UserId>>(
        &self,
        user_id: UID,
        conn_link: CreatedConnLink,
        group_data: GroupShortLinkData,
    ) -> impl Future<Output = PrepareGroupResponse<Self>>;

    fn connect_prepared_contact<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
    ) -> impl Future<Output = ConnectPreparedContactResponse<Self>>;

    fn connect_prepared_group<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = ConnectPreparedGroupResponse<Self>>;

    fn connect_contact_via_address<UID: Into<UserId>, CID: Into<ContactId>>(
        &self,
        user_id: UID,
        contact_id: CID,
    ) -> impl Future<Output = ConnectContactViaAddressResponse<Self>>;

    fn get_chat<CID: Into<ChatId>>(
        &self,
        chat_id: CID,
        pagination: ChatPagination,
    ) -> impl Future<Output = GetChatResponse<Self>>;

    fn get_chat_filtered<CID: Into<ChatId>>(
        &self,
        chat_id: CID,
        pagination: ChatPagination,
        content_tag: MsgContentTag,
    ) -> impl Future<Output = GetChatResponse<Self>>;

    fn mark_messages_read<CID: Into<ChatId>, I: IntoIterator<Item = MessageId>>(
        &self,
        chat_id: CID,
        message_ids: I,
    ) -> impl Future<Output = MarkMessagesReadResponse<Self>>;

    fn mark_message_read<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
    ) -> impl Future<Output = MarkMessagesReadResponse<Self>> {
        self.mark_messages_read(chat_id, std::iter::once(message_id.into()))
    }

    fn contact_info<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
    ) -> impl Future<Output = ContactInfoResult<Self>>;

    fn get_message_info<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
    ) -> impl Future<Output = GetMessageInfoResponse<Self>>;

    fn network_config(&self) -> impl Future<Output = NetworkConfigResult<Self>>;

    fn set_network_config(
        &self,
        config: NetworkConfig,
    ) -> impl Future<Output = SetNetworkConfigResponse<Self>>;

    fn update_network_config<F: FnOnce(&mut NetworkConfig)>(
        &self,
        f: F,
    ) -> impl Future<Output = SetNetworkConfigResponse<Self>> {
        async move {
            let response = self.network_config().await?;

            let mut config = Arc::try_unwrap(response)
                .expect("network config is unique within update scope")
                .network_config;

            f(&mut config);

            self.set_network_config(config).await
        }
    }

    fn get_user_servers<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = GetUserServersResponse<Self>>;
}

impl<C> ClientApiExt for C
where
    C: ClientApi,
{
    async fn users(&self) -> UsersResponse<Self> {
        let mut response = self.list_users().await?;
        let response = Arc::get_mut(&mut response).unwrap();

        Ok(std::mem::take(&mut response.users))
    }

    async fn contacts<UID: Into<UserId>>(&self, user_id: UID) -> ContactsResponse<Self> {
        let mut response = self.api_list_contacts(user_id.into().raw()).await?;
        let response = Arc::get_mut(&mut response).unwrap();

        Ok(std::mem::take(&mut response.contacts))
    }

    async fn groups<UID: Into<UserId>>(&self, user_id: UID) -> GroupsResponse<Self> {
        let mut response = self
            .api_list_groups(ApiListGroups::new(user_id.into().raw()))
            .await?;
        let response = Arc::get_mut(&mut response).unwrap();

        Ok(std::mem::take(&mut response.groups))
    }

    async fn new_user(&self, mut user: NewUser) -> NewUserResponse<Self> {
        match self.create_active_user(user.clone()).await {
            Ok(response) => Ok(response),
            Err(e) => match e
                .bad_response()
                .and_then(|e| e.chat_error())
                .and_then(|e| e.error())
                .and_then(|e| e.invalid_display_name())
            {
                Some(err) => {
                    user.profile.as_mut().unwrap().display_name = err.valid_name.clone();
                    self.create_active_user(user).await
                }
                None => Err(e),
            },
        }
    }

    fn accept_contact<CRID: Into<ContactRequestId>>(
        &self,
        contact_request_id: CRID,
    ) -> impl Future<Output = AcceptContactResponse<Self>> {
        self.api_accept_contact(contact_request_id.into().raw())
    }

    fn reject_contact<CRID: Into<ContactRequestId>>(
        &self,
        contact_request_id: CRID,
        notify: Notify,
    ) -> impl Future<Output = RejectContactResponse<Self>> {
        self.api_reject_contact(ApiRejectContact {
            contact_req_id: contact_request_id.into().raw(),
            notify: notify.into(),
        })
    }

    fn send_message<CID: Into<ChatId>, M: MessageLike>(
        &self,
        cid: CID,
        msg: M,
    ) -> MessageBuilder<'_, Self, M::Kind> {
        let (composed, kind) = msg.into_builder_parts();
        MessageBuilder {
            client: self,
            chat_id: cid.into(),
            live: false,
            sign: false,
            ttl: None,
            msg: composed,
            kind,
        }
    }

    fn multicast_message<I, M>(&self, chat_ids: I, msg: M) -> MulticastBuilder<'_, I, Self, M::Kind>
    where
        I: IntoIterator<Item = ChatId>,
        M: MessageLike,
    {
        let (msg, kind) = msg.into_builder_parts();
        MulticastBuilder {
            client: self,
            chat_ids,
            ttl: None,
            sign: false,
            msg,
            kind,
        }
    }

    fn update_message<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
        new_content: MsgContent,
    ) -> impl Future<Output = UpdateMessageResponse<Self>> {
        self.api_update_chat_item(ApiUpdateChatItem {
            chat_ref: chat_id.into().into_chat_ref(),
            chat_item_id: message_id.into().raw(),
            live_message: false,
            updated_message: UpdatedMessage {
                msg_content: new_content,
                mentions: Default::default(),
                undocumented: Default::default(),
            },
        })
    }

    fn batch_delete_messages<CID: Into<ChatId>, I: IntoIterator<Item = MessageId>>(
        &self,
        chat_id: CID,
        message_ids: I,
        mode: CIDeleteMode,
    ) -> impl Future<Output = DeleteMessageResponse<Self>> {
        self.api_delete_chat_item(
            chat_id.into().into_chat_ref(),
            message_ids.into_iter().map(|id| id.raw()).collect(),
            mode,
        )
    }

    fn batch_message_reactions<
        CID: Into<ChatId>,
        MID: Into<MessageId>,
        I: IntoIterator<Item = Reaction>,
    >(
        &self,
        chat_id: CID,
        message_id: MID,
        reactions: I,
    ) -> impl Future<Output = UpdateMessageReactionsResponse<Self>> {
        let chat_id = chat_id.into();
        let message_id = message_id.into();

        futures::future::join_all(reactions.into_iter().map(|r| {
            let (add, emoji) = match r {
                Reaction::Set(e) => (true, e),
                Reaction::Unset(e) => (false, e),
            };

            self.api_chat_item_reaction(ApiChatItemReaction {
                chat_ref: chat_id.into_chat_ref(),
                chat_item_id: message_id.raw(),
                add,
                reaction: MsgReaction::Emoji {
                    emoji,
                    undocumented: Default::default(),
                },
            })
        }))
    }

    fn accept_file<FID: Into<FileId>>(&self, file_id: FID) -> AcceptFileBuilder<'_, Self> {
        AcceptFileBuilder {
            client: self,
            cmd: ReceiveFile::new(file_id.into().raw()),
        }
    }

    fn reject_file<FID: Into<FileId>>(
        &self,
        file_id: FID,
    ) -> impl Future<Output = RejectFileResponse<Self>> {
        self.cancel_file(file_id.into().raw())
    }

    /// `target` can be SimpleX link or SimpleX name.
    fn initiate_connection(
        &self,
        target: impl Into<String>,
    ) -> impl Future<Output = InitiateConnectionResponse<Self>> {
        self.connect(Connect {
            incognito: false,
            conn_target: Some(target.into()),
        })
    }

    async fn delete_chat<CID: Into<ChatId>>(
        &self,
        chat_id: CID,
        mode: DeleteMode,
    ) -> DeleteChatResponse<Self> {
        let chat_id = chat_id.into();

        self.api_delete_chat(chat_id.into_chat_ref(), mode.into())
            .await
    }

    fn add_member<GID: Into<GroupId>, CID: Into<ContactId>>(
        &self,
        group_id: GID,
        contact_id: CID,
        role: GroupMemberRole,
    ) -> impl Future<Output = AddMemberResponse<Self>> {
        self.api_add_member(group_id.into().raw(), contact_id.into().raw(), role)
    }

    fn join_group<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = JoinGroupResponse<Self>> {
        self.api_join_group(group_id.into().raw())
    }

    fn accept_member<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
        role: GroupMemberRole,
    ) -> impl Future<Output = AcceptMemberResponse<Self>> {
        self.api_accept_member(group_id.into().raw(), member_id.into().raw(), role)
    }

    fn set_members_role<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
        role: GroupMemberRole,
    ) -> impl Future<Output = SetMembersRoleResponse<Self>> {
        self.api_members_role(
            group_id.into().raw(),
            member_ids.into_iter().map(|id| id.raw()).collect(),
            role,
        )
    }

    fn block_members_for_all<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = BlockMembersResponse<Self>> {
        self.api_block_members_for_all(ApiBlockMembersForAll {
            group_id: group_id.into().raw(),
            group_member_ids: member_ids.into_iter().map(|id| id.raw()).collect(),
            blocked: true,
        })
    }

    fn unblock_members_for_all<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = BlockMembersResponse<Self>> {
        self.api_block_members_for_all(ApiBlockMembersForAll {
            group_id: group_id.into().raw(),
            group_member_ids: member_ids.into_iter().map(|id| id.raw()).collect(),
            blocked: false,
        })
    }

    fn remove_members<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = RemoveMembersResponse<Self>> {
        self.api_remove_members(ApiRemoveMembers {
            group_id: group_id.into().raw(),
            group_member_ids: member_ids.into_iter().map(|id| id.raw()).collect(),
            with_messages: false,
        })
    }

    fn remove_members_with_messages<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = RemoveMembersResponse<Self>> {
        self.api_remove_members(ApiRemoveMembers {
            group_id: group_id.into().raw(),
            group_member_ids: member_ids.into_iter().map(|id| id.raw()).collect(),
            with_messages: true,
        })
    }

    fn leave_group<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = LeaveGroupResponse<Self>> {
        self.api_leave_group(group_id.into().raw())
    }

    async fn list_members<GID: Into<GroupId>>(&self, group_id: GID) -> ListMembersResponse<Self> {
        let mut response = self.api_list_members(group_id.into().raw()).await?;
        let response = Arc::get_mut(&mut response).unwrap();
        Ok(std::mem::take(&mut response.group.members))
    }

    fn moderate_messages<GID: Into<GroupId>, I: IntoIterator<Item = MessageId>>(
        &self,
        group_id: GID,
        message_ids: I,
    ) -> impl Future<Output = DeleteMessageResponse<Self>> {
        self.api_delete_member_chat_item(
            group_id.into().raw(),
            message_ids.into_iter().map(|id| id.raw()).collect(),
        )
    }

    async fn update_group_profile<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        mut profile: GroupProfile,
    ) -> UpdateGroupProfileResponse<Self> {
        let group_id = group_id.into().raw();
        match self
            .api_update_group_profile(group_id, profile.clone())
            .await
        {
            Ok(resp) => Ok(resp),
            Err(e) => match e
                .bad_response()
                .and_then(|e| e.chat_error())
                .and_then(|e| e.error())
                .and_then(|e| e.invalid_display_name())
            {
                Some(err) => {
                    profile.display_name = err.valid_name.clone();
                    self.api_update_group_profile(group_id, profile).await
                }
                None => Err(e),
            },
        }
    }

    fn set_group_custom_data<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        data: Option<JsonObject>,
    ) -> impl Future<Output = SetGroupCustomDataResponse<Self>> {
        self.api_set_group_custom_data(ApiSetGroupCustomData {
            group_id: group_id.into().raw(),
            custom_data: data,
        })
    }

    fn set_contact_custom_data<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
        data: Option<JsonObject>,
    ) -> impl Future<Output = SetContactCustomDataResponse<Self>> {
        self.api_set_contact_custom_data(ApiSetContactCustomData {
            contact_id: contact_id.into().raw(),
            custom_data: data,
        })
    }

    fn create_group_link<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        role: GroupMemberRole,
    ) -> impl Future<Output = CreateGroupLinkResult<Self>> {
        self.api_create_group_link(group_id.into().raw(), role)
    }

    fn set_group_link_role<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        role: GroupMemberRole,
    ) -> impl Future<Output = GroupLinkResult<Self>> {
        self.api_group_link_member_role(group_id.into().raw(), role)
    }

    fn delete_group_link<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = DeleteGroupLinkResult<Self>> {
        self.api_delete_group_link(group_id.into().raw())
    }

    fn get_group_link<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = GroupLinkResult<Self>> {
        self.api_get_group_link(group_id.into().raw())
    }

    fn get_group_relays<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = GetGroupRelaysResponse<Self>> {
        self.api_get_group_relays(group_id.into().raw())
    }

    fn add_group_relays<GID: Into<GroupId>, I: IntoIterator<Item = RelayId>>(
        &self,
        group_id: GID,
        relay_ids: I,
    ) -> impl Future<Output = AddGroupRelaysResponse<Self>> {
        self.api_add_group_relays(
            group_id.into().raw(),
            relay_ids.into_iter().map(|id| id.raw()).collect(),
        )
    }

    fn allow_replay_group<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = AllowRelayGroupsResponse<Self>> {
        self.api_allow_relay_group(group_id.into().raw())
    }

    fn create_invitation_link<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = CreateInvitationLinkResponse<Self>> {
        self.api_add_contact(ApiAddContact::new(user_id.into().raw()))
    }

    fn create_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = CreateAddressResponse<Self>> {
        self.api_create_my_address(ApiCreateMyAddress {
            user_id: user_id.into().raw(),
            pq_ratchet: Some(true),
        })
    }

    fn show_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = ShowAddressResponse<Self>> {
        self.api_show_my_address(user_id.into().raw())
    }

    fn configure_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
        settings: AddressSettings,
    ) -> impl Future<Output = ConfigureAddressResponse<Self>> {
        self.api_set_address_settings(ApiSetAddressSettings {
            user_id: user_id.into().raw(),
            pq_ratchet: None,
            settings,
        })
    }

    fn publish_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = SetProfileAddressResponse<Self>> {
        self.api_set_profile_address(ApiSetProfileAddress {
            user_id: user_id.into().raw(),
            enable: true,
        })
    }

    fn hide_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = SetProfileAddressResponse<Self>> {
        self.api_set_profile_address(ApiSetProfileAddress {
            user_id: user_id.into().raw(),
            enable: false,
        })
    }

    fn delete_address<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = DeleteAddressResponse<Self>> {
        self.api_delete_my_address(user_id.into().raw())
    }

    async fn update_profile<UID: Into<UserId>>(
        &self,
        user_id: UID,
        mut profile: Profile,
    ) -> UpdateProfileResponse<Self> {
        let user_id = user_id.into().raw();
        match self.api_update_profile(user_id, profile.clone()).await {
            Ok(resp) => Ok(resp),
            Err(e) => match e
                .bad_response()
                .and_then(|e| e.chat_error())
                .and_then(|e| e.error())
                .and_then(|e| e.invalid_display_name())
            {
                Some(err) => {
                    profile.display_name = err.valid_name.clone();
                    self.api_update_profile(user_id, profile).await
                }
                None => Err(e),
            },
        }
    }

    fn set_contact_prefs<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
        preferences: Preferences,
    ) -> impl Future<Output = SetContactPreferencesResponse<C>> {
        self.api_set_contact_prefs(contact_id.into().raw(), preferences)
    }

    fn connection_plan<UID: Into<UserId>>(
        &self,
        user_id: UID,
        target: impl Into<String>,
    ) -> impl Future<Output = ConnectionPlanResult<Self>> {
        self.connection_plan_full(user_id, target, PlanResolveMode::Unknown, None)
    }

    fn connection_plan_full<UID: Into<UserId>>(
        &self,
        user_id: UID,
        target: impl Into<String>,
        resolve_mode: PlanResolveMode,
        link_owner_sig: Option<LinkOwnerSig>,
    ) -> impl Future<Output = ConnectionPlanResult<Self>> {
        self.api_connect_plan(ApiConnectPlan {
            user_id: user_id.into().raw(),
            connect_target: Some(target.into()),
            resolve_mode,
            link_owner_sig,
        })
    }

    async fn create_group<UID: Into<UserId>>(
        &self,
        user_id: UID,
        mut profile: GroupProfile,
    ) -> CreateGroupResponse<Self> {
        let user_id = user_id.into().raw();
        match self
            .api_new_group(ApiNewGroup::new(user_id, profile.clone()))
            .await
        {
            Ok(resp) => Ok(resp),
            Err(e) => match e
                .bad_response()
                .and_then(|e| e.chat_error())
                .and_then(|e| e.error())
                .and_then(|e| e.invalid_display_name())
            {
                Some(err) => {
                    profile.display_name = err.valid_name.clone();
                    self.api_new_group(ApiNewGroup::new(user_id, profile)).await
                }
                None => Err(e),
            },
        }
    }

    async fn create_public_group<UID: Into<UserId>, I: IntoIterator<Item = RelayId>>(
        &self,
        user_id: UID,
        relay_ids: I,
        mut profile: GroupProfile,
    ) -> CreatePublicGroupResponse<Self> {
        let user_id = user_id.into().raw();
        let relays: Vec<_> = relay_ids.into_iter().map(|id| id.raw()).collect();
        match self
            .api_new_public_group(ApiNewPublicGroup::new(
                user_id,
                relays.clone(),
                profile.clone(),
            ))
            .await
        {
            Ok(resp) => Ok(resp),
            Err(e) => match e
                .bad_response()
                .and_then(|e| e.chat_error())
                .and_then(|e| e.error())
                .and_then(|e| e.invalid_display_name())
            {
                Some(err) => {
                    profile.display_name = err.valid_name.clone();
                    self.api_new_public_group(ApiNewPublicGroup::new(user_id, relays, profile))
                        .await
                }
                None => Err(e),
            },
        }
    }

    fn set_auto_accept_member_contacts<UID: Into<UserId>>(
        &self,
        user_id: UID,
        on: bool,
    ) -> impl Future<Output = SetAutoAcceptMemberContactsResponse<Self>> {
        self.api_set_user_auto_accept_member_contacts(ApiSetUserAutoAcceptMemberContacts {
            user_id: user_id.into().raw(),
            on_off: on,
        })
    }

    fn get_chats<UID: Into<UserId>>(
        &self,
        user_id: UID,
        query: ChatListQuery,
        pagination: Option<PaginationByTime>,
    ) -> impl Future<Output = GetChatsResponse<Self>> {
        self.api_get_chats(ApiGetChats {
            user_id: user_id.into().raw(),
            pending_connections: false,
            pagination,
            query,
        })
    }

    fn share_address<CID: Into<ChatId>>(
        &self,
        to: CID,
    ) -> impl Future<Output = ShareContentResponse<Self>> {
        self.api_share_my_address(to.into().into_chat_ref())
    }

    fn share_chat_content<SRC: Into<ChatId>, DST: Into<ChatId>>(
        &self,
        from: SRC,
        to: DST,
    ) -> impl Future<Output = ShareContentResponse<Self>> {
        self.api_share_chat_msg_content(from.into().into_chat_ref(), to.into().into_chat_ref())
    }

    fn verify_group_domain<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = VerifyGroupDomainResponse<Self>> {
        self.api_verify_group_domain(group_id.into().raw())
    }

    fn set_auto_accept_group_invitations<UID: Into<UserId>>(
        &self,
        user_id: UID,
        on: bool,
    ) -> impl Future<Output = SetAutoAcceptGroupInvitationsResponse<Self>> {
        self.api_set_user_auto_accept_group_invitations(ApiSetUserAutoAcceptGroupInvitations {
            user_id: user_id.into().raw(),
            on_off: on,
        })
    }

    fn send_service_response<UID: Into<UserId>>(
        &self,
        user_id: UID,
        request_id: String,
        response_data: JsonObject,
    ) -> impl Future<Output = SendServiceResponseResult<Self>> {
        self.api_send_service_response(user_id.into().raw(), request_id, response_data)
    }

    fn set_user_domain<UID: Into<UserId>>(
        &self,
        user_id: UID,
        domain: Option<String>,
    ) -> impl Future<Output = SetUserDomainResponse<Self>> {
        self.api_set_user_domain(ApiSetUserDomain {
            user_id: user_id.into().raw(),
            simplex_domain: domain,
        })
    }

    fn add_member_via_group<GID: Into<GroupId>, VGID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        via_group_id: VGID,
        member_id: MID,
        role: GroupMemberRole,
    ) -> impl Future<Output = AddMemberViaGroupResponse<Self>> {
        self.api_add_member_via_group(
            group_id.into().raw(),
            via_group_id.into().raw(),
            member_id.into().raw(),
            role,
        )
    }

    fn create_member_contact<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
    ) -> impl Future<Output = CreateMemberContactResponse<Self>> {
        self.api_create_member_contact(group_id.into().raw(), member_id.into().raw())
    }

    fn send_member_contact_invitation<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
        msg: Option<MsgContent>,
    ) -> impl Future<Output = SendMemberContactInvitationResponse<Self>> {
        self.api_send_member_contact_invitation(ApiSendMemberContactInvitation {
            contact_id: contact_id.into().raw(),
            msg_content: msg,
        })
    }

    fn prepare_contact<UID: Into<UserId>>(
        &self,
        user_id: UID,
        conn_link: CreatedConnLink,
        contact_data: ContactShortLinkData,
    ) -> impl Future<Output = PrepareContactResponse<Self>> {
        self.api_prepare_contact(ApiPrepareContact::new(
            user_id.into().raw(),
            conn_link,
            contact_data,
        ))
    }

    fn prepare_group<UID: Into<UserId>>(
        &self,
        user_id: UID,
        conn_link: CreatedConnLink,
        group_data: GroupShortLinkData,
    ) -> impl Future<Output = PrepareGroupResponse<Self>> {
        self.api_prepare_group(ApiPrepareGroup::new(
            user_id.into().raw(),
            conn_link,
            group_data,
        ))
    }

    fn connect_prepared_contact<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
    ) -> impl Future<Output = ConnectPreparedContactResponse<Self>> {
        self.api_connect_prepared_contact(ApiConnectPreparedContact::new(contact_id.into().raw()))
    }

    fn connect_prepared_group<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = ConnectPreparedGroupResponse<Self>> {
        self.api_connect_prepared_group(ApiConnectPreparedGroup::new(group_id.into().raw()))
    }

    fn connect_contact_via_address<UID: Into<UserId>, CID: Into<ContactId>>(
        &self,
        user_id: UID,
        contact_id: CID,
    ) -> impl Future<Output = ConnectContactViaAddressResponse<Self>> {
        self.api_connect_contact_via_address(ApiConnectContactViaAddress::new(
            user_id.into().raw(),
            contact_id.into().raw(),
        ))
    }

    fn get_chat<CID: Into<ChatId>>(
        &self,
        chat_id: CID,
        pagination: ChatPagination,
    ) -> impl Future<Output = GetChatResponse<Self>> {
        self.api_get_chat(ApiGetChat::new(chat_id.into().into_chat_ref(), pagination))
    }

    fn get_chat_filtered<CID: Into<ChatId>>(
        &self,
        chat_id: CID,
        pagination: ChatPagination,
        content_tag: MsgContentTag,
    ) -> impl Future<Output = GetChatResponse<Self>> {
        self.api_get_chat(ApiGetChat {
            chat_ref: chat_id.into().into_chat_ref(),
            chat_pagination: pagination,
            content_tag: Some(content_tag),
            search: None,
        })
    }

    fn mark_messages_read<CID: Into<ChatId>, I: IntoIterator<Item = MessageId>>(
        &self,
        chat_id: CID,
        message_ids: I,
    ) -> impl Future<Output = MarkMessagesReadResponse<Self>> {
        self.api_chat_items_read(
            chat_id.into().into_chat_ref(),
            message_ids.into_iter().map(|id| id.raw()).collect(),
        )
    }

    fn contact_info<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
    ) -> impl Future<Output = ContactInfoResult<Self>> {
        self.api_contact_info(contact_id.into().raw())
    }

    fn get_message_info<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
    ) -> impl Future<Output = GetMessageInfoResponse<Self>> {
        self.api_get_chat_item_info(chat_id.into().into_chat_ref(), message_id.into().raw())
    }

    fn network_config(&self) -> impl Future<Output = NetworkConfigResult<Self>> {
        self.api_get_network_config()
    }

    fn set_network_config(
        &self,
        config: NetworkConfig,
    ) -> impl Future<Output = SetNetworkConfigResponse<Self>> {
        self.api_set_network_config(config)
    }

    fn get_user_servers<UID: Into<UserId>>(
        &self,
        user_id: UID,
    ) -> impl Future<Output = GetUserServersResponse<Self>> {
        self.api_get_user_servers(user_id.into().raw())
    }

    async fn default_relays(&self) -> DefaultRelaysResponse<Self> {
        let raw = self.send_raw("/relays".to_owned()).await?;
        let response: Self::ResponseShape<'_, util::RelaysResp> =
            serde_json::from_str(&raw).map_err(BadResponseError::InvalidJson)?;

        let response = response.extract_response()?;
        let ids = response
            .user_servers
            .into_iter()
            .flat_map(|g| g.chat_relays)
            .filter_map(|r| {
                if r.enabled {
                    RelayId::try_from(r.chat_relay_id).ok()
                } else {
                    None
                }
            })
            .collect();

        Ok(ids)
    }
}

/// Whether to send a rejection notification when rejecting a contact request.
#[derive(Debug, Clone, Copy, Default)]
pub enum Notify {
    #[default]
    No,
    Yes,
}

impl From<Notify> for bool {
    fn from(n: Notify) -> bool {
        matches!(n, Notify::Yes)
    }
}

pub trait FilterChatItems {
    fn filter_messages(&self) -> impl Iterator<Item = (ChatId, &ChatItem, &MsgContent)>;
}

impl FilterChatItems for Vec<AChatItem> {
    fn filter_messages(&self) -> impl Iterator<Item = (ChatId, &ChatItem, &MsgContent)> {
        self.iter().filter_map(|item| {
            ChatId::from_chat_info(&item.chat_info).and_then(|cid| {
                item.chat_item
                    .content
                    .rcv_msg_content()
                    .map(|msg| (cid, &item.chat_item, msg))
            })
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub enum DeleteMode {
    Full { notify: bool },
    Entity { notify: bool },
    Messages,
}

impl Default for DeleteMode {
    fn default() -> Self {
        Self::Full { notify: true }
    }
}

impl From<DeleteMode> for ChatDeleteMode {
    fn from(mode: DeleteMode) -> Self {
        match mode {
            DeleteMode::Full { notify } => ChatDeleteMode::Full {
                notify,
                undocumented: Default::default(),
            },
            DeleteMode::Entity { notify } => ChatDeleteMode::Entity {
                notify,
                undocumented: Default::default(),
            },
            DeleteMode::Messages => ChatDeleteMode::Messages,
        }
    }
}

// This impl mainly exist to catch breaking changes
impl TryFrom<ChatDeleteMode> for DeleteMode {
    type Error = ChatDeleteMode;

    fn try_from(mode: ChatDeleteMode) -> Result<Self, Self::Error> {
        match mode {
            ChatDeleteMode::Full {
                notify,
                undocumented: _,
            } => Ok(Self::Full { notify }),
            ChatDeleteMode::Entity {
                notify,
                undocumented: _,
            } => Ok(Self::Entity { notify }),
            ChatDeleteMode::Messages => Ok(Self::Messages),
            ChatDeleteMode::Undocumented(_) => Err(mode),
            _ => Err(mode),
        }
    }
}

pub struct AcceptFileBuilder<'a, C: 'a + ?Sized> {
    client: &'a C,
    cmd: ReceiveFile,
}

impl<'a, C: 'a + ?Sized> AcceptFileBuilder<'a, C> {
    pub fn via_user_approved_relays(mut self) -> Self {
        self.cmd.user_approved_relays = true;
        self
    }

    pub fn store_encrypted(mut self) -> Self {
        self.cmd.store_encrypted = Some(true);
        self
    }

    pub fn inline(mut self) -> Self {
        self.cmd.file_inline = Some(true);
        self
    }

    pub fn file_path<P: AsRef<std::path::Path>>(mut self, path: P) -> Self {
        self.cmd.file_path = Some(path.as_ref().display().to_string());
        self
    }
}

impl<'a, C: 'a + ?Sized + ClientApi> IntoFuture for AcceptFileBuilder<'a, C> {
    type Output = Result<ReceiveFileResponse, C::Error>;
    type IntoFuture = Pin<Box<dyn 'a + Send + Future<Output = Self::Output>>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(self.client.receive_file(self.cmd))
    }
}

#[derive(Debug, Clone)]
pub enum Reaction {
    Set(String),
    Unset(String),
}

/// Convenience accessor for the [`CryptoFile`] stored inside a received file item.
///
/// Implemented for [`CIFile`] (direct access) and for [`simploxide_api_types::events::RcvFileComplete`]
/// (drills through `chat_item.chat_item.file`).
pub trait FileSourceExt {
    /// Returns the file source, or `None` if no file source is present.
    fn file_source(&self) -> Option<CryptoFile>;
}

impl FileSourceExt for CIFile {
    fn file_source(&self) -> Option<CryptoFile> {
        self.file_source.clone()
    }
}

impl FileSourceExt for simploxide_api_types::events::RcvFileComplete {
    fn file_source(&self) -> Option<CryptoFile> {
        self.chat_item.chat_item.file.as_ref()?.file_source.clone()
    }
}

/// Convenience accessor for group links
pub trait GroupLinkExt {
    fn link(&self) -> String;
}

impl GroupLinkExt for simploxide_api_types::GroupLink {
    fn link(&self) -> String {
        self.conn_link_contact
            .conn_short_link
            .clone()
            .unwrap_or_else(|| self.conn_link_contact.conn_full_link.clone())
    }
}

impl GroupLinkExt for simploxide_api_types::PreparedGroup {
    fn link(&self) -> String {
        self.conn_link_to_connect
            .conn_short_link
            .clone()
            .unwrap_or_else(|| self.conn_link_to_connect.conn_full_link.clone())
    }
}
