#import <ServiceManagement/ServiceManagement.h>

// Only a packaged app has a login item. Never register a development binary.
uint64_t platelet_login_status(void) {
    @autoreleasepool {
        NSBundle *bundle = NSBundle.mainBundle;
        if (!bundle.bundleIdentifier || ![bundle.bundlePath hasSuffix:@".app"]) return 3;
        switch (SMAppService.mainAppService.status) {
            // A fresh install can have no login record until the first registration.
            case SMAppServiceStatusNotFound:
            case SMAppServiceStatusNotRegistered: return 0;
            case SMAppServiceStatusEnabled: return 1;
            case SMAppServiceStatusRequiresApproval: return 2;
            default: return 3;
        }
    }
}

uint64_t platelet_login_set(uint64_t on) {
    @autoreleasepool {
        uint64_t status = platelet_login_status();
        if (status == 3 || status == on || (on && status == 2)) return status;
        SMAppService *app = SMAppService.mainAppService;
        NSError *error = nil;
        BOOL ok = on ? [app registerAndReturnError:&error] : [app unregisterAndReturnError:&error];
        if (!ok) NSLog(@"Platelet login item: %@", error);
        return platelet_login_status();
    }
}
