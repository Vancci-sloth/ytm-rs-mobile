"""Builds the phone's Material Symbols fonts and the tables for mobile/app/ui/icon.tsx.

    python mobile/tools/material-symbols.py ROUNDED.ttf ROUNDED.codepoints

ROUNDED.ttf is the variable font `MaterialSymbolsRounded[FILL,GRAD,opsz,wght].ttf` and
ROUNDED.codepoints its list of names, both from github.com/google/material-design-icons
(variablefont/). It keeps the glyphs named in M, and writes them at weight 400 as two
static fonts in assets/fonts: MaterialSymbolsRounded-Regular.ttf (outlined) and
MaterialSymbolsRounded-Filled.ttf. Copy them to
mobile/app/android/app/src/main/assets/fonts too, or run prebuild. It prints `M` (our
names to codepoints) and `SYMBOL_OF` (Lucide's glyphs to ours) to paste into icon.tsx.

Needs fontTools (`pip install fonttools`).
"""
import os
import sys
import tempfile

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

FONTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'assets', 'fonts')

# Our name for an icon, and Material Symbols' name for it.
M = dict(
 HOME='home', SEARCH='search', BOOKMARK='bookmark', BOOKMARK_BORDER='bookmark', BOOKMARK_ADDED='bookmark_added', GROUP='group', CAST='cast', CAST_CONNECTED='cast_connected',
 MORE_VERT='more_vert', PLAY='play_arrow', PAUSE='pause', NEXT='skip_next', PREVIOUS='skip_previous', SHUFFLE='shuffle', REPEAT='repeat', REPEAT_ONE='repeat_one',
 THUMB_UP='thumb_up', THUMB_DOWN='thumb_down', DOWN='keyboard_arrow_down', UP='keyboard_arrow_up', RIGHT='chevron_right', LEFT='chevron_left', BACK='arrow_back', FORWARD='arrow_forward', CLOSE='close',
 HEADPHONES='headphones', VIDEO='smart_display', PLAYLIST_ADD='playlist_add', PLAYLIST_ADDED='playlist_add_check', PLAYLIST_REMOVE='playlist_remove', DOWNLOAD='download', DOWNLOAD_DONE='download_done',
 SHARE='reply', RADIO='sensors', COMMENT='chat', LYRICS='format_quote', LIBRARY_ADD='bookmark', LIBRARY_ADDED='bookmark_added', DRAG='drag_handle', PERSON='person', ACCOUNT='account_circle', ACCOUNT_BOX='account_box',
 HISTORY='history', NORTH_WEST='north_west', MIC='mic', SORT='sort', CHECK='check', ADD='add', QUEUE_MUSIC='queue_music', PLAYLIST_PLAY='playlist_play', PLAY_NEXT='queue_play_next', ADD_TO_QUEUE='low_priority',
 FULLSCREEN='fullscreen', FULLSCREEN_EXIT='fullscreen_exit', OPEN_FULL='open_in_full', PIP='picture_in_picture', EDIT='edit', DELETE='delete', ALBUM='album', ARTIST='artist', CREDITS='groups', PIN='keep', PIN_OFF='keep_off',
 SETTINGS='settings', HELP='help', GRID='grid_view', LIST='format_list_bulleted', EXPAND='expand_more', COLLAPSE='expand_less', NOTIFICATIONS='notifications', MUSIC_NOTE='music_note', EQUALIZER='graphic_eq',
 TRENDING='trending_up', MOOD='mood', NEW_RELEASES='new_releases', PODCASTS='podcasts', EXPLORE='explore', LIBRARY='library_music', CROWN='crown', VOLUME='volume_up', FAVORITE='favorite',
 LOGOUT='logout', LOGIN='login', LINK='link', COPY='content_copy', UPLOAD='upload', FOLDER='folder_open', INFO='info', TUNE='tune', PALETTE='palette', TIMER='timer', REFRESH='refresh', CANCEL='cancel', ERROR='error',
 OPEN_IN_NEW='open_in_new', SPEED='speed', SLEEP='bedtime', DEVICES='devices', QR='qr_code', MORE_HORIZ='more_horiz', MENU='menu', FILTER='filter_list', SYNC='sync', LOCK='lock', STAR='star',
 VISIBILITY='visibility', BLOCK='block', FLAG='flag', PERSON_ADD='person_add', REMOVE='remove', DROP_DOWN='arrow_drop_down', LANGUAGE='language', IMAGE='image', SWAP='swap_vert', SPEAKER='speaker', STOP='stop',
)
LUCIDE = dict(HOUSE='HOME', COMPASS='EXPLORE', LIBRARY='LIBRARY', USERS='GROUP', CROWN='CROWN', HEADPHONES='HEADPHONES', SETTINGS='SETTINGS', VOLUME_2='VOLUME', CIRCLE_USER='ACCOUNT', USER='PERSON',
 SEARCH='SEARCH', HISTORY='HISTORY', X='CLOSE', CHEVRON_LEFT='BACK', CHEVRON_RIGHT='RIGHT', CHEVRON_UP='UP', CHEVRON_DOWN='DOWN', SHUFFLE='SHUFFLE', SKIP_BACK='PREVIOUS', SKIP_FORWARD='NEXT',
 REPEAT='REPEAT', REPEAT_1='REPEAT_ONE', PLAY='PLAY', PAUSE='PAUSE', LIST_MUSIC='QUEUE_MUSIC', MIC_VOCAL='LYRICS', HEART='FAVORITE', MUSIC='MUSIC_NOTE', ELLIPSIS_VERTICAL='MORE_VERT',
 THUMBS_DOWN='THUMB_DOWN', THUMBS_UP='THUMB_UP', TRASH_2='DELETE', LIST_PLUS='PLAYLIST_ADD', LIST_MINUS='PLAYLIST_REMOVE', LIST_CHECKS='PLAYLIST_ADDED', RADIO='RADIO', DISC_3='ALBUM', CHECK='CHECK',
 EXPAND='FULLSCREEN', SHRINK='FULLSCREEN_EXIT', PICTURE_IN_PICTURE='PIP', MAXIMIZE_2='OPEN_FULL', UPLOAD='UPLOAD', LOG_OUT='LOGOUT', LINK='LINK', COPY='COPY', DOWNLOAD='DOWNLOAD', FOLDER_OPEN='FOLDER',
 PIN='PIN', PIN_OFF='PIN_OFF')


def main(font, codepoints):
    cp = {}
    for line in open(codepoints):
        name, code = line.split()
        cp[name] = int(code, 16)
    missing = [v for v in M.values() if v not in cp]
    assert not missing, missing
    unis = sorted({cp[v] for v in M.values()})
    opts = subset.Options()
    opts.layout_features = []
    opts.notdef_outline = True
    opts.glyph_names = False
    f = TTFont(font)
    s = subset.Subsetter(opts)
    s.populate(unicodes=unis)
    s.subset(f)
    sub = os.path.join(tempfile.mkdtemp(), 'sub.ttf')
    f.save(sub)
    for fill, tag in ((0, 'Regular'), (1, 'Filled')):
        inst = instancer.instantiateVariableFont(TTFont(sub), {'FILL': fill, 'wght': 400, 'GRAD': 0, 'opsz': 24})
        family = 'MaterialSymbolsRounded-' + tag
        for rec in inst['name'].names:
            if rec.nameID in (1, 4, 6, 16):
                rec.string = family
            if rec.nameID in (2, 17):
                rec.string = 'Regular'
        inst.save(os.path.join(FONTS, family + '.ttf'))
    print('export const M = {')
    for k, v in M.items():
        print("  %s: '%su{%04x}'," % (k, chr(92), cp[v]))
    print('} as const;')
    print('const SYMBOL_OF: Record<string, string> = {')
    for k, v in LUCIDE.items():
        print('  [I.%s]: M.%s,' % (k, v))
    print('};')
    print('// %d glyphs' % len(unis))


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
