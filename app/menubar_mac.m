// The menu bar item: an NSStatusItem and its menu. `menubar.blood` says what is in it; everything here
// runs on the window's thread, as AppKit wants.
//
// Objective-C, because Blood 0.0.19's own calls to it (`@objc`) reached the wrong method in this app:
// `systemStatusBar` arrived as another selector of the program's, and stopped it at launch.
#import <AppKit/AppKit.h>
#include <stdint.h>

extern uint64_t blood_ui_post_event(uint64_t host, uint64_t kind, uint64_t mods, int64_t a, int64_t b);

@interface PlateletMenuTarget : NSObject
@end

static NSStatusItem *g_item;
static NSMenu *g_menu;
static PlateletMenuTarget *g_target;
// The window told of a choice, and the kind of event it is told with.
static uint64_t g_host, g_kind;

@implementation PlateletMenuTarget
- (void)picked:(NSMenuItem *)row {
    (void)blood_ui_post_event(g_host, g_kind, 0, row.tag, 0);
}
@end

static NSString *text(const uint8_t *bytes, uint64_t len) {
    NSString *s = [[NSString alloc] initWithBytes:bytes length:len encoding:NSUTF8StringEncoding];
    return s ? s : @"";
}

// Puts the item in the menu bar, with the picture in `file` drawn in the menu bar's own colour.
void platelet_menu_add(uint64_t host, uint64_t kind, const uint8_t *file, uint64_t file_len) {
    @autoreleasepool {
        g_host = host;
        g_kind = kind;
        if (!g_target) g_target = [PlateletMenuTarget new];
        g_item = [NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
        NSImage *drop = [[NSImage alloc] initWithContentsOfFile:text(file, file_len)];
        if (!drop) drop = [NSImage imageWithSystemSymbolName:@"drop.fill" accessibilityDescription:nil];
        drop.size = NSMakeSize(18, 18);
        drop.template = YES;
        drop.accessibilityDescription = @"Platelet";
        g_item.button.image = drop;
        g_item.button.toolTip = @"Platelet";
    }
}

void platelet_menu_remove(void) {
    @autoreleasepool {
        if (g_item) [NSStatusBar.systemStatusBar removeStatusItem:g_item];
        g_item = nil;
        g_menu = nil;
    }
}

// Starts a new menu: rows follow, then platelet_menu_done.
void platelet_menu_begin(void) {
    @autoreleasepool {
        g_menu = [NSMenu new];
        g_menu.autoenablesItems = NO;
    }
}

// A row, with a line over it if it is `apart`. `mods` are 1 for ⌘, 2 ⇧, 4 ⌥, 8 ⌃.
void platelet_menu_row(uint64_t tag, const uint8_t *title, uint64_t title_len, const uint8_t *key, uint64_t key_len, uint64_t mods, uint64_t apart) {
    @autoreleasepool {
        if (apart) [g_menu addItem:NSMenuItem.separatorItem];
        NSMenuItem *row = [[NSMenuItem alloc] initWithTitle:text(title, title_len) action:@selector(picked:) keyEquivalent:text(key, key_len)];
        row.keyEquivalentModifierMask = ((mods & 1) ? NSEventModifierFlagCommand : 0) | ((mods & 2) ? NSEventModifierFlagShift : 0)
            | ((mods & 4) ? NSEventModifierFlagOption : 0) | ((mods & 8) ? NSEventModifierFlagControl : 0);
        row.target = g_target;
        row.tag = (NSInteger)tag;
        [g_menu addItem:row];
    }
}

void platelet_menu_done(void) {
    @autoreleasepool { g_item.menu = g_menu; }
}

// One pasteboard item lets the receiving app choose formatted text or the Markdown source.
uint64_t platelet_rich(const uint8_t *plain, uint64_t plain_len, const uint8_t *html, uint64_t html_len) {
    NSPasteboardItem *item = [NSPasteboardItem new];
    if (![item setData:[NSData dataWithBytes:html length:html_len] forType:NSPasteboardTypeHTML] ||
        ![item setString:text(plain, plain_len) forType:NSPasteboardTypeString]) return 0;
    NSPasteboard *pb = NSPasteboard.generalPasteboard;
    [pb clearContents];
    return [pb writeObjects:@[item]] ? 1 : 0;
}
