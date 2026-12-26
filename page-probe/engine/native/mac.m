#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>
#import <QuartzCore/QuartzCore.h>
#import <objc/runtime.h>

// Only the trusted main frame talks to Rust. All access, including release, is on the main queue.
extern void flux_web_receive(void *, uint32_t, const void *, size_t);
static NSString *utf8(const void *p, size_t n) {
    return [[NSString alloc] initWithBytes:p length:n encoding:NSUTF8StringEncoding];
}

@interface FluxBoardWebView : WKWebView
@end
@implementation FluxBoardWebView
- (void)draggingEnded:(id<NSDraggingInfo>)sender {}
- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender { return NSDragOperationNone; }
- (NSDragOperation)draggingUpdated:(id<NSDraggingInfo>)sender { return NSDragOperationNone; }
- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender { return NO; }
- (void)rightMouseDown:(NSEvent *)event {}
- (BOOL)performKeyEquivalent:(NSEvent *)event {
    if ((event.modifierFlags & NSEventModifierFlagCommand) &&
        [@[@"v",@"c",@"x",@"s",@"p",@"o"] containsObject:event.charactersIgnoringModifiers.lowercaseString])
        return YES;
    return [super performKeyEquivalent:event];
}
@end

@interface FluxBoardPage : NSObject<WKNavigationDelegate,WKScriptMessageHandler, WKUIDelegate>
@property(nonatomic,weak) NSView *metal;
@property(nonatomic,strong) FluxBoardWebView *web;
@property(nonatomic,assign) void *context;
@property(nonatomic,assign) BOOL interactive, started, loading, initialized, capturing;
@property(nonatomic,strong) NSMutableArray<NSString *> *pending;
@end

static char pageKey;
static IMP originalHit;
static NSView *hit(NSView *view, SEL sel, NSPoint point) {
    FluxBoardPage *owner=objc_getAssociatedObject(view,&pageKey);
    if (owner.interactive && !owner.web.hidden && NSPointInRect(point,owner.web.frame))
        return nil;
    return ((NSView *(*)(id,SEL,NSPoint))originalHit)(view,sel,point);
}
static BOOL installHit(NSView *view) {
    Class cls=NSClassFromString(@"GPUIView");
    if (!cls || ![view isKindOfClass:cls]) return NO;
    SEL selector=@selector(hitTest:);
    if (originalHit) return class_getMethodImplementation(cls,selector)==(IMP)hit;
    Method method=class_getInstanceMethod(cls,selector);
    if (!method) return NO;
    originalHit=method_getImplementation(method);
    return class_addMethod(cls,selector,(IMP)hit,method_getTypeEncoding(method));
}

@implementation FluxBoardPage
- (void)send:(NSString *)message {
    if (!self.context) return;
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
    if (!NSThread.isMainThread || !metal.superview || !installHit(metal)) return NULL;
    FluxBoardPage *page=[FluxBoardPage new];
    page.metal=metal;
    page.context=context;
    page.pending=[NSMutableArray arrayWithObjects:utf8(load,l),utf8(data,d),nil];
    WKWebViewConfiguration *config=[WKWebViewConfiguration new];
    config.websiteDataStore=WKWebsiteDataStore.nonPersistentDataStore;
    config.preferences.javaScriptCanOpenWindowsAutomatically=NO;
    config.mediaTypesRequiringUserActionForPlayback=WKAudiovisualMediaTypeAll;
    [config.userContentController addScriptMessageHandler:page name:@"board"];
    FluxBoardWebView *web=[[FluxBoardWebView alloc] initWithFrame:NSMakeRect(0,0,1,1) configuration:config];
    page.web=web;
    web.navigationDelegate=page;
    web.UIDelegate=page;
    web.hidden=YES;
    web.wantsLayer=YES;
    web.layer.masksToBounds=YES;
    web.allowsLinkPreview=NO;
    web.allowsBackForwardNavigationGestures=NO;
    [metal.superview addSubview:web positioned:NSWindowBelow relativeTo:metal];
    objc_setAssociatedObject(metal,&pageKey,page,OBJC_ASSOCIATION_RETAIN_NONATOMIC);
    NSString *shell=utf8(host,h);
    NSString *rules=@"[{\"trigger\":{\"url-filter\":\"^https?:\"},\"action\":{\"type\":\"block\"}},{\"trigger\":{\"url-filter\":\"^wss?:\"},\"action\":{\"type\":\"block\"}},{\"trigger\":{\"url-filter\":\"^ftp:\"},\"action\":{\"type\":\"block\"}},{\"trigger\":{\"url-filter\":\"^file:\"},\"action\":{\"type\":\"block\"}}]";
    __weak FluxBoardPage *weak=page;
    [WKContentRuleListStore.defaultStore compileContentRuleListForIdentifier:@"flux.board.offline.v1"
        encodedContentRuleList:rules completionHandler:^(WKContentRuleList *list, NSError *error){
            FluxBoardPage *owner=weak;
            if (!owner.context) return;
            if (!list || error) {flux_web_receive(owner.context,2,NULL,0);return;}
            [owner.web.configuration.userContentController addContentRuleList:list];
            [owner.web loadHTMLString:shell baseURL:nil];
        }];
    return (__bridge_retained void *)page;
}

void flux_web_position(void *ptr,const float *r, float radius,bool interactive) {
    FluxBoardPage *owner=(__bridge FluxBoardPage *)ptr;
    NSView *metal=owner.metal;
    if (!metal.superview) return;
    NSRect frame=NSMakeRect(r[0],metal.flipped?r[1]:NSHeight(metal.bounds)-r[1]-r[3],r[2],r[3]);
    owner.web.frame=[metal convertRect:frame toView:metal.superview];
    owner.web.layer.cornerRadius=MAX(0,radius);
    owner.web.hidden=NO;
    owner.interactive=interactive;
}
void flux_web_send(void *ptr,const void *bytes,size_t n) {
    [(__bridge FluxBoardPage *)ptr send:utf8(bytes,n)];
}
void flux_web_snapshot(void *ptr) {
    FluxBoardPage *owner=(__bridge FluxBoardPage *)ptr;
    if (owner.capturing || owner.web.hidden || !owner.initialized) return;
    owner.capturing=YES;
    WKSnapshotConfiguration *config=[WKSnapshotConfiguration new];
    config.snapshotWidth=@(MIN(NSWidth(owner.web.bounds),1000.));
    __weak FluxBoardPage *weak=owner;
    [owner.web takeSnapshotWithConfiguration:config completionHandler:^(NSImage *image,NSError *error) {
        FluxBoardPage *page=weak;
        page.capturing=NO;
        if(error || !image || !page.context) return;
        NSBitmapImageRep *bitmap=[NSBitmapImageRep imageRepWithData:image.TIFFRepresentation];
        NSData *bytes=[bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        if(bytes) flux_web_receive(page.context,1,bytes.bytes,bytes.length);
    }];
}
void flux_web_hide(void *ptr) {
    FluxBoardPage *owner=(__bridge FluxBoardPage *)ptr;
    owner.interactive=NO;
    NSWindow *win=owner.web.window;
    if ([win.firstResponder isKindOfClass:NSView.class] &&
        [(NSView *)win.firstResponder isDescendantOf:owner.web]) [win makeFirstResponder:owner.metal];
    owner.web.hidden=YES;
}
void flux_web_close(void *ptr) {
    flux_web_hide(ptr);
    FluxBoardPage *owner=(__bridge_transfer FluxBoardPage *)ptr;
    if (owner.metal && objc_getAssociatedObject(owner.metal,&pageKey)==owner)
        objc_setAssociatedObject(owner.metal,&pageKey,nil,OBJC_ASSOCIATION_RETAIN_NONATOMIC);
    void *context=owner.context;
    owner.context=NULL;
    owner.web.UIDelegate=nil;
    owner.web.navigationDelegate=nil;
    [owner.web.configuration.userContentController removeScriptMessageHandlerForName:@"board"];
    [owner.web stopLoading];
    [owner.web removeFromSuperview];
    flux_web_receive(context,3,NULL,0);
}
