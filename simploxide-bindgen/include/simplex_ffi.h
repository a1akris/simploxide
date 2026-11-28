// Ported from simplex-chat/src/Simplex/Chat/Mobile.hs
//
// WARNING: linking the SimpleX library makes your code subject to the AGPL-3.0

#ifndef _SIMPLEX_FFI_H
#define _SIMPLEX_FFI_H

// GHC StablePtr to a stable pointer
typedef long* chat_ctrl;

void hs_init_with_rtsopts(int *argc, char **argv[]);
void hs_thread_done(void);

// DB
char *chat_migrate_init(const char *path, const char *key, const char *confirm, chat_ctrl *ctrl);
char *chat_migrate_init_key(const char *path, const char *key, int keepKey, const char *confirm, int backgroundMode, chat_ctrl *ctrl);
char *chat_migrate_init_queue(const char *path, const char *key, const char *confirm, int queueSize, chat_ctrl *ctrl);
char *chat_close_store(chat_ctrl ctrl);
char *chat_reopen_store(chat_ctrl ctrl);

// Commands
char *chat_send_cmd(chat_ctrl ctrl, const char *cmd);
char *chat_send_cmd_retry(chat_ctrl ctrl, const char *cmd, int retryNum);
char *chat_send_remote_cmd(chat_ctrl ctrl, int remoteHostId, const char *cmd);
char *chat_send_remote_cmd_retry(chat_ctrl ctrl, int remoteHostId, const char *cmd, int retryNum);

// Events
char *chat_recv_msg(chat_ctrl ctrl);
char *chat_recv_msg_wait(chat_ctrl ctrl, int wait);

// Utils
char *chat_parse_markdown(const char *str);
char *chat_parse_server(const char *str);
char *chat_parse_uri(const char *str, int safe);
char *chat_password_hash(const char *pwd, const char *salt);
char *chat_valid_name(const char *name);
char *chat_parse_badge_code(const char *code);
int   chat_json_length(const char *str);

// Files and media
char *chat_write_file(chat_ctrl ctrl, const char *path, const char *data, int len);
char *chat_read_file(const char *path, const char *key, const char *nonce);
char *chat_encrypt_file(chat_ctrl ctrl, const char *fromPath, const char *toPath);
char *chat_decrypt_file(const char *fromPath, const char *key, const char *nonce, const char *toPath);
char *chat_encrypt_media(chat_ctrl ctrl, const char *key, const char *frame, int len);
char *chat_decrypt_media(const char *key, const char *frame, int len);

// Images
char *chat_resize_image_uri(const char *data, int len, int maxSize);
char *chat_resize_image(const char *data, int len, int maxSize, int png);
char *chat_resize_image_file_uri(const char *path, int maxSize);
char *chat_resize_image_file(const char *path, int maxSize, int png);
char *chat_resize_image_fd_uri(int fd, int maxSize);
char *chat_resize_image_fd(int fd, int maxSize, int png);

// Badges
char *chat_badge_keygen(void);
char *chat_badge_issue(const char *key);

#endif /* _SIMPLEX_FFI_H */
