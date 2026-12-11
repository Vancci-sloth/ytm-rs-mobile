"""Which drawing stands at which codepoint of each font.

The codepoints are the ones the app already names: `theme::icon` (src/theme.rs) and `I`
(mobile/app/ui/icon.tsx) for ICONS, `M` (icon.tsx) for SYMBOLS. They are those of the
Lucide and Material Symbols subsets these fonts replaced; ICONS' from 0xEE00 on are ours,
for what used to be drawn from path data. A `(name, True)` is the solid drawing.
"""

ICONS = {
    0xE039: 'airplay', 0xE06A: 'cast', 0xE06C: 'check', 0xE06D: 'chevron_down', 0xE06E: 'chevron_left', 0xE06F: 'chevron_right',
    0xE070: 'chevron_up', 0xE09B: 'compass', 0xE09E: 'copy', 0xE0B2: 'download', 0xE0B7: 'more_vert', 0xE0F1: 'headphones',
    0xE0F2: 'heart', 0xE0F5: 'home', 0xE100: 'library', 0xE102: 'link', 0xE10A: 'loader', 0xE10E: 'logout', 0xE113: 'open_full',
    0xE11B: 'close_full', 0xE122: 'music', 0xE12E: 'pause', 0xE13C: 'play', 0xE13D: 'add', 0xE142: 'radio', 0xE146: 'repeat',
    0xE151: 'search', 0xE154: 'settings', 0xE15E: 'shuffle', 0xE15F: 'previous', 0xE160: 'next', 0xE189: 'thumb_down',
    0xE18A: 'thumb_up', 0xE18E: 'delete', 0xE19E: 'upload', 0xE19F: 'person', 0xE1A4: 'group', 0xE1AA: 'volume_low',
    0xE1AB: 'volume', 0xE1AC: 'volume_off', 0xE1B2: 'close', 0xE1D0: 'playlist_added', 0xE1D6: 'crown', 0xE1F5: 'history',
    0xE1FD: 'repeat_one', 0xE210: 'monitor_speaker', 0xE21A: 'fullscreen', 0xE220: 'fullscreen_exit', 0xE23E: 'playlist_remove',
    0xE23F: 'playlist_add', 0xE247: 'folder', 0xE259: 'pin', 0xE2B6: 'pin_off', 0xE2E0: 'queue_music', 0xE2E2: 'playlist_play',
    0xE349: 'mic_vocal', 0xE3AF: 'pip', 0xE412: 'sparkles', 0xE461: 'account', 0xE494: 'album',
    # Ours.
    0xEE00: 'sliders', 0xEE01: 'clapperboard', 0xEE02: 'shield', 0xEE03: 'palette', 0xEE04: 'paintbrush', 0xEE05: 'image',
    0xEE06: 'gamepad', 0xEE07: 'keyboard', 0xEE08: 'wrench', 0xEE09: 'info', 0xEE0A: 'edit', 0xEE0B: 'tune', 0xEE0C: 'wifi_off',
    0xEE0D: 'smartphone', 0xEE0E: ('heart', True), 0xEE0F: ('thumb_down', True), 0xEE10: ('thumb_up', True), 0xEE11: 'refresh',
}

SYMBOLS = {
    0xE019: 'album', 0xE01A: 'artist', 0xE030: 'library', 0xE034: 'pause', 0xE037: 'play', 0xE03B: 'playlist_add',
    0xE03D: 'queue_music', 0xE040: 'repeat', 0xE041: 'repeat_one', 0xE043: 'shuffle', 0xE044: 'next', 0xE045: 'previous',
    0xE047: 'stop', 0xE050: 'volume', 0xE05F: 'playlist_play', 0xE065: 'playlist_added', 0xE066: 'play_next', 0xE0C9: 'comment',
    0xE145: 'add', 0xE14D: 'copy', 0xE152: 'filter', 0xE15B: 'remove', 0xE15E: 'share', 0xE164: 'sort', 0xE16D: 'add_to_queue',
    0xE1B8: 'equalizer', 0xE241: 'list', 0xE244: 'quote', 0xE250: 'link', 0xE25D: 'drag', 0xE2C8: 'folder', 0xE307: 'cast',
    0xE308: 'cast_connected', 0xE313: 'chevron_down', 0xE316: 'chevron_up', 0xE31D: 'mic', 0xE326: 'devices', 0xE32D: 'speaker',
    0xE3F4: 'image', 0xE405: 'music_note', 0xE40A: 'palette', 0xE425: 'timer', 0xE429: 'tune', 0xE51E: 'radio',
    0xE599: 'bookmark_added', 0xE5C4: 'arrow_back', 0xE5C5: 'drop_down', 0xE5C8: 'arrow_forward', 0xE5CB: 'chevron_left',
    0xE5CC: 'chevron_right', 0xE5CD: 'close', 0xE5CE: 'chevron_up', 0xE5CF: 'chevron_down', 0xE5D0: 'fullscreen',
    0xE5D1: 'fullscreen_exit', 0xE5D2: 'menu', 0xE5D3: 'more_horiz', 0xE5D4: 'more_vert', 0xE5D5: 'refresh', 0xE627: 'sync',
    0xE668: 'check', 0xE6F9: 'pin_off', 0xE7F5: 'notifications', 0xE851: 'account_box', 0xE87A: 'compass', 0xE87E: 'heart',
    0xE888: 'cancel', 0xE88E: 'info', 0xE899: 'lock', 0xE89E: 'open_in_new', 0xE8AA: 'pip', 0xE8B3: 'history', 0xE8B8: 'settings',
    0xE8D5: 'swap', 0xE8E5: 'trending', 0xE8E7: 'bookmark', 0xE8F4: 'visibility', 0xE8FD: 'help', 0xE92E: 'delete', 0xE9B0: 'grid',
    0xE9B2: 'home', 0xE9BA: 'logout', 0xE9E4: 'speed', 0xEA07: 'language', 0xEA21: 'group', 0xEA22: 'mood', 0xEA4D: 'person_add',
    0xEA77: 'login', 0xEB80: 'playlist_remove', 0xECB3: 'crown', 0xEF6B: 'qr', 0xEF76: 'new_releases', 0xEF7A: 'search',
    0xF01F: 'headphones', 0xF027: 'pin', 0xF048: 'podcasts', 0xF06A: 'video', 0xF08C: 'block', 0xF090: 'download',
    0xF091: 'download_done', 0xF097: 'edit', 0xF09A: 'star', 0xF09B: 'upload', 0xF0C6: 'flag', 0xF0D3: 'person', 0xF159: 'sleep',
    0xF1CE: 'open_full', 0xF1E2: 'north_west', 0xF20B: 'account', 0xF233: 'groups', 0xF577: 'thumb_up', 0xF578: 'thumb_down',
    0xF8B6: 'error',
}
