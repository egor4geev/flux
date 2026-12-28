#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>
#import <QuartzCore/QuartzCore.h>
// GPUIView registers this method at class creation. A view without it is unsupported.
@interface NSView (FluxNativeSurface)
- (void)fluxSetNativeRect:(NSRect)rect;
@end

// Only the trusted main frame talks to Rust. All access, including release, is on the main queue.
extern void flux_web_receive(void *, uint32_t, const void *, size_t);
static NSString *utf8(const void *p, size_t n) {
    return [[NSString alloc] initWithBytes:p length:n encoding:NSUTF8StringEncoding];
}

@interface FluxBoardWebView : WKWebView
@property(nonatomic,weak) NSView *overlayTarget;
@property(nonatomic,copy) NSArray<NSValue *> *overlayBounds;
@end
@implementation FluxBoardWebView
// GPUIView passes hits in its transparent rectangle to this sibling. Return just
// each occluding area to GPUI without hiding WebKit or changing its focus.
- (NSView *)hitTest:(NSPoint)point {
    if (self.overlayTarget && NSPointInRect(point, self.frame) && !self.hidden) {
        for (NSValue *rect in self.overlayBounds)
            if (NSPointInRect(point, rect.rectValue)) return self.overlayTarget;
    }
    return [super hitTest:point];
}
- (void)draggingEnded:(id<NSDraggingInfo>)sender {}
- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender { return NSDragOperationNone; }
- (NSDragOperation)draggingUpdated:(id<NSDraggingInfo>)sender { return NSDragOperationNone; }
- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender { return NO; }
- (void)rightMouseDown:(NSEvent *)event {}
- (BOOL)performKeyEquivalent:(NSEvent *)event {
    NSResponder *target=self.window.firstResponder;
    if (![target isKindOfClass:NSView.class] || ![(NSView *)target isDescendantOf:self]) return NO;
    return [super performKeyEquivalent:event];
}
@end

@interface FluxBoardPage : NSObject<WKNavigationDelegate,WKScriptMessageHandler, WKUIDelegate, WKURLSchemeHandler>
@property(nonatomic,strong) NSMutableDictionary<NSNumber *,id<WKURLSchemeTask>> *resources;
@property(nonatomic,assign) uint32_t nextResource;
@property(nonatomic,weak) NSView *metal;
@property(nonatomic,strong) id keys;
@property(nonatomic,strong) FluxBoardWebView *web;
@property(nonatomic,assign) void *context;
@property(nonatomic,assign) BOOL interactive, started, loading, initialized, capturing;
@property(nonatomic,strong) NSMutableArray<NSString *> *pending;
@end

static BOOL webHasFocus(FluxBoardPage *owner, NSWindow *win) {
    NSResponder *target=win.firstResponder;
    return [target isKindOfClass:NSView.class] && [(NSView *)target isDescendantOf:owner.web];
}
static void restoreFocus(FluxBoardPage *owner) {
    NSWindow *win=owner.web.window;
    if (win && owner.metal && webHasFocus(owner, win)) [win makeFirstResponder:owner.metal];
}
static void forwardToMetal(NSView *metal, NSEvent *e) {
    if ((e.modifierFlags & NSEventModifierFlagCommand)!=0) {
        if (![metal performKeyEquivalent:e]) [NSApp.mainMenu performKeyEquivalent:e];
    } else {
        [metal keyDown:e];
    }
}

// Intercept only events in this page, before AppKit dispatches key equivalents to WebKit.
// Physical keys work even while typing with a non-Latin layout.
static id monitorKeys(FluxBoardPage *page) {
    __weak FluxBoardPage *weak=page;
    NSEventMask mask=NSEventMaskKeyDown | NSEventMaskLeftMouseDown |
        NSEventMaskRightMouseDown | NSEventMaskOtherMouseDown;
    return [NSEvent addLocalMonitorForEventsMatchingMask:mask handler:^NSEvent *(NSEvent *e) {
        FluxBoardPage *owner=weak;
        if(!owner || !e.window || owner.web.window!=e.window) return e;
        BOOL inPage=webHasFocus(owner,e.window);
        // A click in the page can leave the composer's native responder in place.
        // Transfer focus on the actual hit, preserving WebKit's focused child and
        // letting AppKit deliver the original event exactly once.
        if (e.type!=NSEventTypeKeyDown) {
            if (!inPage && (!owner.interactive || owner.web.hidden)) return e;
            NSView *root=e.window.contentView;
            NSPoint pt=root.superview ? [root.superview convertPoint:e.locationInWindow fromView:nil]
                                      : e.locationInWindow;
            NSView *hit=[root hitTest:pt];
            BOOL onPage=owner.interactive && [hit isDescendantOf:owner.web];
            if (inPage && !onPage) [e.window makeFirstResponder:owner.metal];
            if (!inPage && onPage) [e.window makeFirstResponder:owner.web];
            return e;
        }
        if (!inPage) return e;
        NSView *metal=owner.metal;
        if (!owner.interactive) {
            [e.window makeFirstResponder:metal];
            forwardToMetal(metal, e);
            return nil;
        }
        BOOL command=(e.modifierFlags & NSEventModifierFlagCommand)!=0;
        if(command && (e.keyCode==8 || e.keyCode==9 || e.keyCode==7)) return nil;
        BOOL otherMod=(e.modifierFlags & (NSEventModifierFlagControl | NSEventModifierFlagOption))!=0;
        // Keep text-field editing shortcuts (Cmd+A/Z/Backspace/Arrows) inside the board input.
        if(command && !otherMod && (e.keyCode==0 || e.keyCode==6 || e.keyCode==51 ||
            (e.keyCode>=123 && e.keyCode<=126))) return e;
        BOOL board=(e.modifierFlags & NSEventModifierFlagOption)!=0 && e.keyCode==2;
        if(!command && !board && e.keyCode!=53) return e;
        [e.window makeFirstResponder:metal];
        forwardToMetal(metal, e);
        return nil;
    }];
}

@implementation FluxBoardPage
- (void)webView:(WKWebView *)web startURLSchemeTask:(id<WKURLSchemeTask>)task {
    NSString *url=task.request.URL.absoluteString;
    if(!self.context || self.resources.count>=16 || self.nextResource>=1024 ||
       ![task.request.HTTPMethod isEqualToString:@"GET"] ||
       ![url hasPrefix:@"flux-preview://localhost/"] || url.length>4120){
        [task didFailWithError:[NSError errorWithDomain:NSURLErrorDomain code:NSURLErrorResourceUnavailable userInfo:nil]];
        return;
    }
    NSNumber *key=@(++self.nextResource);
    self.resources[key]=task;
    NSData *request=[[NSString stringWithFormat:@"%@ %@",key,url] dataUsingEncoding:NSUTF8StringEncoding];
    flux_web_receive(self.context,5,request.bytes,request.length);
    __weak FluxBoardPage *weak=self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,12*NSEC_PER_SEC),dispatch_get_main_queue(),^{
        FluxBoardPage *owner=weak;
        id<WKURLSchemeTask> pending=owner.resources[key];
        if(!pending) return;
        [owner.resources removeObjectForKey:key];
        [pending didFailWithError:[NSError errorWithDomain:NSURLErrorDomain code:NSURLErrorTimedOut userInfo:nil]];
    });
}
- (void)webView:(WKWebView *)web stopURLSchemeTask:(id<WKURLSchemeTask>)task {
    for(NSNumber *key in self.resources.allKeys){
        if(self.resources[key]==task) [self.resources removeObjectForKey:key];
    }
}
- (void)send:(NSString *)message {
    if (!self.context || !message) return;
    if (!self.initialized) {
        if (self.pending.count<32) [self.pending addObject:message];
        return;
    }
    // Neither untrusted markup nor data is ever interpolated into JavaScript.
    [self.web callAsyncJavaScript:@"window.fluxDeliver(JSON.parse(payload))"
        arguments:@{@"payload":message} inFrame:nil inContentWorld:WKContentWorld.pageWorld
        completionHandler:nil];
}
- (void)webView:(WKWebView *)web decidePolicyForNavigationAction:(WKNavigationAction *)action
    decisionHandler:(void (^)(WKNavigationActionPolicy))handler {
    NSString *url=action.request.URL.absoluteString;
    BOOL initial=!self.started && action.targetFrame.mainFrame && [url isEqualToString:@"about:blank"];
    BOOL source=action.targetFrame && !action.targetFrame.mainFrame &&
        ([url isEqualToString:@"about:srcdoc"] || [url isEqualToString:@"about:blank"]);
    if (initial) self.started=YES;
    handler((initial || source) && !action.shouldPerformDownload ?
            WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}
- (void)webView:(WKWebView *)web decidePolicyForNavigationResponse:(WKNavigationResponse *)response
    decisionHandler:(void (^)(WKNavigationResponsePolicy))handler {
    handler(response.canShowMIMEType ? WKNavigationResponsePolicyAllow : WKNavigationResponsePolicyCancel);
}
- (void)webView:(WKWebView *)web didFinishNavigation:(WKNavigation *)navigation {
    if (!self.context || self.initialized) return;
    self.initialized=YES;
    for (NSString *cmd in self.pending) [self send:cmd];
    [self.pending removeAllObjects];
}
- (void)webView:(WKWebView *)web didFailProvisionalNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    if (error.code!=NSURLErrorCancelled) flux_web_receive(self.context,2,NULL,0);
}
- (void)webView:(WKWebView *)web didFailNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    if (error.code!=NSURLErrorCancelled) flux_web_receive(self.context,2,NULL,0);
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)web {
    flux_web_receive(self.context,2,NULL,0);
}
- (void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)message {
    if (!self.context || !message.frameInfo.mainFrame || ![message.body isKindOfClass:NSString.class] ||
        [(NSString *)message.body length]>4096) return;
    NSData *data=[message.body dataUsingEncoding:NSUTF8StringEncoding];
    flux_web_receive(self.context,0,data.bytes,data.length);
}
- (WKWebView *)webView:(WKWebView *)view createWebViewWithConfiguration:(WKWebViewConfiguration *)config
  forNavigationAction:(WKNavigationAction *)action windowFeatures:(WKWindowFeatures *)features { return nil; }
- (void)webView:(WKWebView *)web runOpenPanelWithParameters:(WKOpenPanelParameters *)parameters
  initiatedByFrame:(WKFrameInfo *)frame completionHandler:(void (^)(NSArray<NSURL *> *))completion { completion(nil); }
- (void)webView:(WKWebView *)web requestMediaCapturePermissionForOrigin:(WKSecurityOrigin *)origin
    initiatedByFrame:(WKFrameInfo *)frame type:(WKMediaCaptureType)type
    decisionHandler:(void (^)(WKPermissionDecision))handler API_AVAILABLE(macos(12.0)) {
    handler(WKPermissionDecisionDeny);
}
@end

void *flux_web_new(NSView *metal,void *context,const void *host,size_t h,const void *load,size_t l,const void *data,size_t d){
    if (!NSThread.isMainThread || !metal.superview || ![metal respondsToSelector:@selector(fluxSetNativeRect:)]) return NULL;
    FluxBoardPage *page=[FluxBoardPage new];
    page.metal=metal;
    page.context=context;
    page.pending=[NSMutableArray arrayWithObjects:utf8(load,l),utf8(data,d),nil];
    WKWebViewConfiguration *config=[WKWebViewConfiguration new];
    NSString *shell=utf8(host,h);
    BOOL preview=[shell containsString:@"base-uri flux-preview://localhost"];
    if(preview){
        page.resources=[NSMutableDictionary dictionary];
        [config setURLSchemeHandler:page forURLScheme:@"flux-preview"];
    }
    config.websiteDataStore=WKWebsiteDataStore.nonPersistentDataStore;
    config.preferences.javaScriptCanOpenWindowsAutomatically=NO;
    config.mediaTypesRequiringUserActionForPlayback=WKAudiovisualMediaTypeAll;
    [config.userContentController addScriptMessageHandler:page name:@"board"];
    FluxBoardWebView *web=[[FluxBoardWebView alloc] initWithFrame:NSMakeRect(0,0,1,1) configuration:config];
    page.web=web;
    web.overlayTarget=metal;
    web.navigationDelegate=page;
    web.UIDelegate=page;
    web.hidden=YES;
    web.wantsLayer=YES;
    web.layer.masksToBounds=YES;
    web.allowsLinkPreview=NO;
    web.allowsBackForwardNavigationGestures=NO;
    [metal.superview addSubview:web positioned:NSWindowBelow relativeTo:metal];
    page.keys=monitorKeys(page);

    // Only the static rule set is cached. No page data or per-board identifier goes to disk.
    NSString *rules=@"[{\"trigger\":{\"url-filter\":\".*\"},\"action\":{\"type\":\"block\"}},{\"trigger\":{\"url-filter\":\"^about:\"},\"action\":{\"type\":\"ignore-previous-rules\"}},{\"trigger\":{\"url-filter\":\"^data:\"},\"action\":{\"type\":\"ignore-previous-rules\"}},{\"trigger\":{\"url-filter\":\"^blob:\"},\"action\":{\"type\":\"ignore-previous-rules\"}}]";
    if(preview) rules=[[rules substringToIndex:rules.length-1] stringByAppendingString:@",{\"trigger\":{\"url-filter\":\"^flux-preview://localhost/\"},\"action\":{\"type\":\"ignore-previous-rules\"}}]"];
    __weak FluxBoardPage *weak=page;
    [WKContentRuleListStore.defaultStore compileContentRuleListForIdentifier:(preview ? @"flux.board.local.v1" : @"flux.board.offline.v2")
        encodedContentRuleList:rules completionHandler:^(WKContentRuleList *list, NSError *error){
            FluxBoardPage *owner=weak;
            if (!owner.context) return;
            if (!list || error) {flux_web_receive(owner.context,2,NULL,0);return;}
            [owner.web.configuration.userContentController addContentRuleList:list];
            [owner.web loadHTMLString:shell baseURL:nil];
        }];
    return (__bridge_retained void *)page;
}

void flux_web_overlay(void *ptr,const float *r,size_t count) {
    FluxBoardPage *owner=(__bridge FluxBoardPage *)ptr;
    NSView *metal=owner.metal;
    if (!metal.superview) return;
    if (!count) { owner.web.overlayBounds=nil; return; }
    NSMutableArray *areas=[NSMutableArray arrayWithCapacity:count];
    for (size_t i=0;i<count;i++,r+=4) {
        NSRect rect=NSMakeRect(r[0],metal.flipped?r[1]:NSHeight(metal.bounds)-r[1]-r[3],r[2],r[3]);
        [areas addObject:[NSValue valueWithRect:[metal convertRect:rect toView:metal.superview]]];
    }
    owner.web.overlayBounds=areas;
}
void flux_web_position(void *ptr,const float *r, float radius,bool interactive) {
    FluxBoardPage *owner=(__bridge FluxBoardPage *)ptr;
    NSView *metal=owner.metal;
    if (!metal.superview) return;
    NSRect frame=NSMakeRect(r[0],metal.flipped?r[1]:NSHeight(metal.bounds)-r[1]-r[3],r[2],r[3]);
    NSRect next=[metal convertRect:frame toView:metal.superview];
    if (!NSEqualRects(owner.web.frame, next)) owner.web.frame=next;
    CGFloat clamped=MAX(0,radius);
    if (fabs(owner.web.layer.cornerRadius-clamped)>0.25) owner.web.layer.cornerRadius=clamped;
    if (owner.web.hidden) owner.web.hidden=NO;
    owner.interactive=interactive;
    [metal fluxSetNativeRect:interactive ? next : NSZeroRect];
    if (!interactive) restoreFocus(owner);
}
void flux_web_send(void *ptr,const void *bytes,size_t n) {
    [(__bridge FluxBoardPage *)ptr send:utf8(bytes,n)];
}
void flux_web_snapshot(void *ptr) {
    FluxBoardPage *owner=(__bridge FluxBoardPage *)ptr;
    if (owner.capturing || owner.web.hidden || !owner.initialized ||
        NSWidth(owner.web.bounds)<1. || NSHeight(owner.web.bounds)<1.) {
        flux_web_receive(owner.context,4,NULL,0);
        return;
    }
    owner.capturing=YES;
    WKSnapshotConfiguration *config=[WKSnapshotConfiguration new];
    config.snapshotWidth=@(MIN(NSWidth(owner.web.bounds),1000.));
    __weak FluxBoardPage *weak=owner;
    [owner.web takeSnapshotWithConfiguration:config completionHandler:^(NSImage *image,NSError *error) {
        FluxBoardPage *page=weak;
        page.capturing=NO;
        if(!page.context) return;
        if(error || !image) {flux_web_receive(page.context,4,NULL,0);return;}
        NSBitmapImageRep *bitmap=[NSBitmapImageRep imageRepWithData:image.TIFFRepresentation];
        NSData *bytes=[bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        flux_web_receive(page.context,bytes.length ? 1 : 4,bytes.bytes,bytes.length);
    }];
}
void flux_web_hide(void *ptr) {
    FluxBoardPage *owner=(__bridge FluxBoardPage *)ptr;
    owner.interactive=NO;
    [owner.metal fluxSetNativeRect:NSZeroRect];
    restoreFocus(owner);
    owner.web.hidden=YES;
}
void flux_web_close(void *ptr) {
    flux_web_hide(ptr);
    FluxBoardPage *owner=(__bridge_transfer FluxBoardPage *)ptr;
    if(owner.keys) [NSEvent removeMonitor:owner.keys];
    owner.keys=nil;
    void *context=owner.context;
    owner.context=NULL;
    [owner.resources removeAllObjects];
    owner.web.UIDelegate=nil;
    owner.web.navigationDelegate=nil;
    [owner.web.configuration.userContentController removeScriptMessageHandlerForName:@"board"];
    [owner.web stopLoading];
    [owner.web removeFromSuperview];
    owner.web=nil;
    flux_web_receive(context,3,NULL,0);
}

void flux_web_respond(void *ptr,uint32_t key,uint16_t status,const void *mime,size_t m,const void *bytes,size_t n){
    FluxBoardPage *owner=(__bridge FluxBoardPage *)ptr;
    id<WKURLSchemeTask> task=owner.resources[@(key)];
    if(!task) return;
    NSDictionary *headers=@{@"Content-Type":utf8(mime,m),@"Access-Control-Allow-Origin":@"*",
        @"Cache-Control":@"no-store",@"X-Content-Type-Options":@"nosniff"};
    NSHTTPURLResponse *response=[[NSHTTPURLResponse alloc] initWithURL:task.request.URL statusCode:status HTTPVersion:@"HTTP/1.1" headerFields:headers];
    [task didReceiveResponse:response];
    if(n && owner.resources[@(key)]) [task didReceiveData:[NSData dataWithBytes:bytes length:n]];
    if(owner.resources[@(key)]){
        [owner.resources removeObjectForKey:@(key)];
        [task didFinish];
    }
}
