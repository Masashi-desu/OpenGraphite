import AppKit

/// 論理名（日本語）: タブレットの入力を受け取る編集ウィンドウ
/// 概要: ペンツールで始まったタブレットの一筆だけを共通キャンバスへ渡し、通常のクリックは WebView 側で処理します。
@MainActor
final class CanvasWindow: NSWindow {
    weak var surface: WebSurface?
    private var erasers = Set<Int>()
    private var activeDevice: Int?
    private var lastSample: (TimeInterval, NSPoint)?
    private var drawingTool = false
    private var blocked = false
    private var focused = false

    /// 論理名（日本語）: 画面と入力対象の同期
    /// 処理概要: 編集ツールとダイアログの状態を、キャンバスと同じ命令から取得します。
    /// - Parameter data: 操作画面がキャンバスへ送る表示命令。
    func configureTablet(_ data: [String: Any]) {
        switch data["kind"] as? String {
        case "shield":
            blocked = data["blocked"] as? Bool == true
        case "model", "tools":
            if data["kind"] as? String == "model" { focused = data["focus"] is [String: Any] }
            drawingTool = ["pen", "eraser"].contains(data["tool"] as? String ?? "") && data["interacting"] as? Bool != true
        default: return
        }
        if !acceptsTablet { cancelTablet() }
    }

    private var acceptsTablet: Bool { drawingTool && !blocked && !focused && surface?.ready == true }

    /// 論理名（日本語）: タブレットイベントの振り分け
    /// 処理概要: 入力種別を先に確認し、タブレット専用のプロパティを通常のマウスから読まないようにします。
    /// - Parameter event: AppKit がこのウィンドウへ送ったイベント。
    override func sendEvent(_ event: NSEvent) {
        let mouse = event.type == .leftMouseDown || event.type == .leftMouseDragged || event.type == .leftMouseUp
        if event.type == .tabletProximity || (mouse && event.subtype == .tabletProximity) {
            let id = event.deviceID
            if event.isEnteringProximity && event.pointingDeviceType == .eraser { erasers.insert(id) }
            else { erasers.remove(id) }
        } else if event.type == .changeMode && acceptsTablet {
            if activeDevice == nil { surface?.event("tablet", ["phase": "mode"]) }
            return
        } else if (event.type == .tabletPoint || (mouse && event.subtype == .tabletPoint)),
                  let area = surface?.view.superview, !area.isHidden {
            let phase = event.type == .leftMouseDown ? "down" : event.type == .leftMouseUp ? "up" : "move"
            let point = area.convert(event.locationInWindow, from: nil)
            if tabletSample(phase, device: event.deviceID, point: point, time: event.timestamp,
                            pressure: event.pressure, tilt: event.tilt) { return }
        }
        super.sendEvent(event)
    }

    /// 論理名（日本語）: 一筆の入力処理
    /// 処理概要: 接触時のデバイスと表示領域を固定し、同じサンプルが二経路で届いた場合は一度だけ採用します。
    /// - Parameters:
    ///   - phase: 接触、移動または離脱。
    ///   - device: タブレット機器の識別子。
    ///   - point: 左上原点のキャンバス内座標。
    ///   - time: 入力の時刻。
    ///   - pressure: 正規化前の筆圧。
    ///   - tilt: 水平方向と垂直方向の傾き。
    /// - Returns: タブレット用に受け取り、WebView への通常配送を止める場合に真。
    func tabletSample(_ phase: String, device: Int, point: NSPoint, time: TimeInterval,
                      pressure: Float, tilt: NSPoint) -> Bool {
        guard acceptsTablet, let area = surface?.view.superview, !area.isHidden else { return false }
        if phase == "down" {
            guard activeDevice == nil else { return true }
            guard area.hitTest(area.convert(point, to: area.superview)) != nil else { return false }
            activeDevice = device
        }
        guard let activeDevice else { return false }
        guard activeDevice == device else { return true }
        if phase == "move", let lastSample, lastSample.0 == time && lastSample.1 == point { return true }
        lastSample = (time, point)
        surface?.event("tablet", [
            "phase": phase, "x": point.x, "y": point.y, "pressure": pressure,
            "tiltX": tilt.x, "tiltY": tilt.y, "eraser": erasers.contains(device)
        ])
        if phase == "up" { self.activeDevice = nil; lastSample = nil }
        return true
    }

    /// 論理名（日本語）: 書きかけの線の取り消し
    /// 処理概要: ウィンドウを離れた場合に、その後の入力を同じ線として扱わないようにします。
    func cancelTablet() {
        guard activeDevice != nil else { return }
        activeDevice = nil
        lastSample = nil
        surface?.event("tablet", ["phase": "cancel"])
    }

    /// 論理名（日本語）: 操作対象ウィンドウの変更
    /// 処理概要: タブレットの接触と消しゴムの接近情報を解除します。
    override func resignKey() {
        cancelTablet()
        erasers.removeAll()
        super.resignKey()
    }
}
