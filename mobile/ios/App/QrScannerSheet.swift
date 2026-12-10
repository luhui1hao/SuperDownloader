import AVFoundation
import CoreImage
import PhotosUI
import SwiftUI
import UIKit
import VisionKit

/// Native QR scanner screen for scanning desktop Cookie sync QR codes.
/// Uses Apple's first-party VisionKit `DataScannerViewController` (iOS 16+) when available,
/// with a hardened `AVCaptureSession` fallback and explicit camera interruption diagnostics.
struct QrScannerSheet: View {
    @Environment(\.dismiss) private var dismiss
    let onScanned: (String) -> Void

    @State private var cameraPermission: AVAuthorizationStatus = AVCaptureDevice.authorizationStatus(for: .video)
    @State private var isCameraReady = false
    @State private var scannerError: String?
    @State private var interruptionNotice: String?
    @State private var selectedPhotoItem: PhotosPickerItem?

    private var canUseVisionKitScanner: Bool {
        DataScannerViewController.isSupported && DataScannerViewController.isAvailable
    }

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()

            if cameraPermission == .authorized {
                if canUseVisionKitScanner {
                    VisionKitQrScannerView(
                        onReady: {
                            isCameraReady = true
                        },
                        onCodeDetected: { code in
                            SdHaptics.light()
                            dismiss()
                            onScanned(code)
                        },
                        onError: { message in
                            scannerError = message
                        }
                    )
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .ignoresSafeArea()
                } else {
                    AvFoundationQrCameraView(
                        onRunningChange: { running in
                            isCameraReady = running
                        },
                        onInterruptionChange: { notice in
                            interruptionNotice = notice
                        },
                        onCodeDetected: { code in
                            SdHaptics.light()
                            dismiss()
                            onScanned(code)
                        },
                        onError: { message in
                            scannerError = message
                        }
                    )
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .ignoresSafeArea()
                }

                if !isCameraReady && scannerError == nil && interruptionNotice == nil {
                    VStack(spacing: 10) {
                        ProgressView()
                            .tint(.white)
                        Text("正在启动相机…")
                            .font(.subheadline)
                            .foregroundStyle(.white.opacity(0.85))
                    }
                }

                if scannerError == nil && interruptionNotice == nil {
                    scannerOverlay
                }
            } else if cameraPermission == .notDetermined {
                VStack(spacing: 12) {
                    ProgressView()
                        .tint(.white)
                    Text("正在请求相机权限…")
                        .font(.subheadline)
                        .foregroundStyle(.white.opacity(0.85))
                }
            } else {
                VStack(spacing: 14) {
                    Image(systemName: "camera.fill")
                        .font(.largeTitle)
                        .foregroundStyle(.white.opacity(0.75))
                    Text("需要相机权限以扫描同步二维码")
                        .font(.callout.weight(.semibold))
                        .foregroundStyle(.white)
                    Text("请在「系统设置 → SuperDownloader」开启相机权限，或返回使用「粘贴链接」完成同步。")
                        .font(.caption)
                        .foregroundStyle(.white.opacity(0.75))
                        .multilineTextAlignment(.center)
                        .padding(.horizontal, 28)

                    Button {
                        if let url = URL(string: UIApplication.openSettingsURLString) {
                            UIApplication.shared.open(url)
                        }
                    } label: {
                        Text("前往系统设置")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 20)
                            .padding(.vertical, 11)
                            .background(SdColors.primary, in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
            }

            if let notice = scannerError ?? interruptionNotice {
                VStack(spacing: 12) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .font(.title2)
                        .foregroundStyle(SdColors.warning)
                    Text(notice)
                        .font(.subheadline)
                        .foregroundStyle(.white)
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                    Button {
                        dismiss()
                    } label: {
                        Text("返回改用「粘贴链接」")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 18)
                            .padding(.vertical, 10)
                            .background(SdColors.primary, in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
                .padding(22)
                .background(.black.opacity(0.82), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                .padding(.horizontal, 24)
            }

            VStack {
                HStack {
                    Spacer()

                    PhotosPicker(selection: $selectedPhotoItem, matching: .images) {
                        Text("相册选图")
                            .font(.subheadline.weight(.medium))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 14)
                            .padding(.vertical, 8)
                            .background(.black.opacity(0.52), in: Capsule())
                    }
                    .buttonStyle(.plain)

                    Button {
                        dismiss()
                    } label: {
                        Text("关闭")
                            .font(.subheadline.weight(.medium))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 16)
                            .padding(.vertical, 8)
                            .background(.black.opacity(0.52), in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
                .padding(.horizontal, 18)
                .padding(.top, 18)

                Spacer()

                if cameraPermission == .authorized && scannerError == nil && interruptionNotice == nil {
                    Text("对准桌面端 SuperDownloader 设置页的同步二维码")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 16)
                        .padding(.vertical, 9)
                        .background(.black.opacity(0.55), in: Capsule())
                        .padding(.bottom, 36)
                }
            }
        }
        .onAppear {
            cameraPermission = AVCaptureDevice.authorizationStatus(for: .video)
        }
        .onReceive(NotificationCenter.default.publisher(for: UIApplication.willEnterForegroundNotification)) { _ in
            cameraPermission = AVCaptureDevice.authorizationStatus(for: .video)
        }
        .task {
            if cameraPermission == .notDetermined {
                let granted = await AVCaptureDevice.requestAccess(for: .video)
                await MainActor.run {
                    cameraPermission = granted ? .authorized : .denied
                }
            }
        }
        .onChange(of: selectedPhotoItem) { item in
            guard let item else { return }
            Task {
                defer { selectedPhotoItem = nil }
                guard let data = try? await item.loadTransferable(type: Data.self),
                      let code = Self.detectQrCode(in: data) else {
                    scannerError = "所选图片中未识别到有效的二维码，请重试。"
                    return
                }
                SdHaptics.light()
                dismiss()
                onScanned(code)
            }
        }
        .task(id: cameraPermission) {
            guard cameraPermission == .authorized else { return }
            try? await Task.sleep(nanoseconds: 4_000_000_000)
            if !Task.isCancelled && !isCameraReady && scannerError == nil && interruptionNotice == nil {
                interruptionNotice = "相机画面未能启动。如果你正在 Mac 上使用「iPhone 镜像」，系统会屏蔽手机摄像头；请在真机屏幕上直接打开扫码，或返回使用「粘贴链接」。"
            }
        }
    }

    private var scannerOverlay: some View {
        GeometryReader { geo in
            let frameSize: CGFloat = min(250, geo.size.width - 72)
            ZStack {
                Color.black.opacity(0.35)
                    .mask(
                        Rectangle()
                            .overlay(
                                RoundedRectangle(cornerRadius: 22, style: .continuous)
                                    .frame(width: frameSize, height: frameSize)
                                    .blendMode(.destinationOut)
                            )
                            .compositingGroup()
                    )

                RoundedRectangle(cornerRadius: 22, style: .continuous)
                    .strokeBorder(SdColors.primary, lineWidth: 2.5)
                    .frame(width: frameSize, height: frameSize)
                    .shadow(color: .black.opacity(0.35), radius: 8)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .ignoresSafeArea()
        .allowsHitTesting(false)
    }

    private static func detectQrCode(in imageData: Data) -> String? {
        guard let ciImage = CIImage(data: imageData),
              let detector = CIDetector(
                  ofType: CIDetectorTypeQRCode,
                  context: nil,
                  options: [CIDetectorAccuracy: CIDetectorAccuracyHigh]
              ) else {
            return nil
        }
        let features = detector.features(in: ciImage)
        for feature in features {
            if let qr = feature as? CIQRCodeFeature,
               let msg = qr.messageString?.trimmingCharacters(in: .whitespacesAndNewlines),
               !msg.isEmpty {
                return msg
            }
        }
        return nil
    }
}

// MARK: - Primary Scanner: VisionKit DataScannerViewController (iOS 16+)

private struct VisionKitQrScannerView: UIViewControllerRepresentable {
    let onReady: () -> Void
    let onCodeDetected: (String) -> Void
    let onError: (String) -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(onCodeDetected: onCodeDetected, onError: onError)
    }

    func makeUIViewController(context: Context) -> VisionKitContainerController {
        let container = VisionKitContainerController(
            delegate: context.coordinator,
            onReady: onReady,
            onError: onError
        )
        return container
    }

    func updateUIViewController(_ uiViewController: VisionKitContainerController, context: Context) {}

    final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        private let onCodeDetected: (String) -> Void
        private let onError: (String) -> Void
        private var didDetect = false

        init(onCodeDetected: @escaping (String) -> Void, onError: @escaping (String) -> Void) {
            self.onCodeDetected = onCodeDetected
            self.onError = onError
        }

        func dataScanner(
            _ dataScanner: DataScannerViewController,
            didAdd addedItems: [RecognizedItem],
            allItems: [RecognizedItem]
        ) {
            handleItems(addedItems, scanner: dataScanner)
        }

        func dataScanner(_ dataScanner: DataScannerViewController, didTapOn item: RecognizedItem) {
            handleItems([item], scanner: dataScanner)
        }

        func dataScanner(
            _ dataScanner: DataScannerViewController,
            becameUnavailableWithError error: DataScannerViewController.ScanningUnavailable
        ) {
            switch error {
            case .cameraRestricted:
                onError("相机被系统限制或当前不可用（例如正在使用 iPhone 镜像或访问限制）。请在真机屏幕上扫码或使用「粘贴链接」。")
            case .unsupported:
                onError("当前设备不支持实时扫描，请改用「粘贴链接」。")
            @unknown default:
                onError("相机暂时不可用（\(error.localizedDescription)），请改用「粘贴链接」。")
            }
        }

        private func handleItems(_ items: [RecognizedItem], scanner: DataScannerViewController) {
            guard !didDetect else { return }
            for item in items {
                if case .barcode(let barcode) = item,
                   let value = barcode.payloadStringValue?.trimmingCharacters(in: .whitespacesAndNewlines),
                   !value.isEmpty {
                    didDetect = true
                    scanner.stopScanning()
                    onCodeDetected(value)
                    return
                }
            }
        }
    }
}

private final class VisionKitContainerController: UIViewController {
    private weak var scannerDelegate: DataScannerViewControllerDelegate?
    private let onReady: () -> Void
    private let onError: (String) -> Void
    private var scannerController: DataScannerViewController?
    private var hasStarted = false

    init(
        delegate: DataScannerViewControllerDelegate,
        onReady: @escaping () -> Void,
        onError: @escaping (String) -> Void
    ) {
        self.scannerDelegate = delegate
        self.onReady = onReady
        self.onError = onError
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black

        let scanner = DataScannerViewController(
            recognizedDataTypes: [.barcode(symbologies: [.qr])],
            qualityLevel: .balanced,
            recognizesMultipleItems: false,
            isHighFrameRateTrackingEnabled: false,
            isPinchToZoomEnabled: true,
            isGuidanceEnabled: false,
            isHighlightingEnabled: true
        )
        scanner.delegate = scannerDelegate
        addChild(scanner)
        scanner.view.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(scanner.view)
        NSLayoutConstraint.activate([
            scanner.view.topAnchor.constraint(equalTo: view.topAnchor),
            scanner.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            scanner.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            scanner.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
        ])
        scanner.didMove(toParent: self)
        self.scannerController = scanner
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        guard !hasStarted, let scanner = scannerController else { return }
        hasStarted = true
        do {
            try scanner.startScanning()
            onReady()
        } catch {
            onError("无法启动相机扫描（\(error.localizedDescription)）。如果正在使用 iPhone 镜像，请直接在手机上扫码或改用「粘贴链接」。")
        }
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        scannerController?.stopScanning()
    }
}

// MARK: - Fallback Scanner: AVFoundation AVCaptureSession

private final class CameraPreviewUIView: UIView {
    override class var layerClass: AnyClass {
        AVCaptureVideoPreviewLayer.self
    }

    var videoPreviewLayer: AVCaptureVideoPreviewLayer {
        layer as! AVCaptureVideoPreviewLayer
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        updateVideoOrientation()
    }

    func updateVideoOrientation() {
        guard let connection = videoPreviewLayer.connection else { return }
        if #available(iOS 17.0, *) {
            if connection.isVideoRotationAngleSupported(90) {
                connection.videoRotationAngle = 90
            }
        } else if connection.isVideoOrientationSupported {
            connection.videoOrientation = .portrait
        }
    }
}

private struct AvFoundationQrCameraView: UIViewRepresentable {
    let onRunningChange: (Bool) -> Void
    let onInterruptionChange: (String?) -> Void
    let onCodeDetected: (String) -> Void
    let onError: (String) -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(
            onRunningChange: onRunningChange,
            onInterruptionChange: onInterruptionChange,
            onCodeDetected: onCodeDetected,
            onError: onError
        )
    }

    func makeUIView(context: Context) -> CameraPreviewUIView {
        let previewView = CameraPreviewUIView()
        previewView.backgroundColor = .black
        previewView.videoPreviewLayer.videoGravity = .resizeAspectFill
        previewView.videoPreviewLayer.session = context.coordinator.session
        context.coordinator.previewView = previewView
        context.coordinator.start()
        return previewView
    }

    func updateUIView(_ uiView: CameraPreviewUIView, context: Context) {
        uiView.updateVideoOrientation()
    }

    static func dismantleUIView(_ uiView: CameraPreviewUIView, coordinator: Coordinator) {
        coordinator.stop()
        uiView.videoPreviewLayer.session = nil
    }

    final class Coordinator: NSObject, AVCaptureMetadataOutputObjectsDelegate {
        let session = AVCaptureSession()
        private let sessionQueue = DispatchQueue(label: "com.luhui.superdownloader.qr-camera")
        private let onRunningChange: (Bool) -> Void
        private let onInterruptionChange: (String?) -> Void
        private let onCodeDetected: (String) -> Void
        private let onError: (String) -> Void

        weak var previewView: CameraPreviewUIView?
        private var captureDevice: AVCaptureDevice?
        private var isConfigured = false
        private var didDetect = false
        private var observers: [NSObjectProtocol] = []

        init(
            onRunningChange: @escaping (Bool) -> Void,
            onInterruptionChange: @escaping (String?) -> Void,
            onCodeDetected: @escaping (String) -> Void,
            onError: @escaping (String) -> Void
        ) {
            self.onRunningChange = onRunningChange
            self.onInterruptionChange = onInterruptionChange
            self.onCodeDetected = onCodeDetected
            self.onError = onError
            super.init()
            observeSessionNotifications()
        }

        deinit {
            for token in observers {
                NotificationCenter.default.removeObserver(token)
            }
        }

        private func observeSessionNotifications() {
            let center = NotificationCenter.default
            observers.append(
                center.addObserver(
                    forName: .AVCaptureSessionDidStartRunning,
                    object: session,
                    queue: .main
                ) { [weak self] _ in
                    self?.previewView?.updateVideoOrientation()
                    self?.onRunningChange(true)
                }
            )
            observers.append(
                center.addObserver(
                    forName: .AVCaptureSessionDidStopRunning,
                    object: session,
                    queue: .main
                ) { [weak self] _ in
                    self?.onRunningChange(false)
                }
            )
            observers.append(
                center.addObserver(
                    forName: .AVCaptureSessionWasInterrupted,
                    object: session,
                    queue: .main
                ) { [weak self] note in
                    let rawReason = note.userInfo?[AVCaptureSessionInterruptionReasonKey] as? Int
                    let reason = rawReason.flatMap(AVCaptureSession.InterruptionReason.init(rawValue:))
                    let msg: String
                    switch reason {
                    case .videoDeviceNotAvailableInBackground:
                        msg = "相机在当前状态不可用（例如正在使用 iPhone 镜像或应用处于后台）。请在真机屏幕上扫码或使用「粘贴链接」。"
                    case .videoDeviceInUseByAnotherClient:
                        msg = "相机正被其他应用占用，请稍后重试或使用「粘贴链接」。"
                    case .videoDeviceNotAvailableWithMultipleForegroundApps:
                        msg = "多任务分屏模式下无法使用相机，请全屏打开或使用「粘贴链接」。"
                    case .videoDeviceNotAvailableDueToSystemPressure:
                        msg = "设备温度或系统负载过高，相机已暂停。"
                    default:
                        msg = "相机被系统中断，请直接在手机屏幕上打开扫码或改用「粘贴链接」。"
                    }
                    self?.onInterruptionChange(msg)
                }
            )
            observers.append(
                center.addObserver(
                    forName: .AVCaptureSessionInterruptionEnded,
                    object: session,
                    queue: .main
                ) { [weak self] _ in
                    self?.onInterruptionChange(nil)
                }
            )
            observers.append(
                center.addObserver(
                    forName: .AVCaptureSessionRuntimeError,
                    object: session,
                    queue: .main
                ) { [weak self] note in
                    let err = note.userInfo?[AVCaptureSessionErrorKey] as? NSError
                    let msg = err?.localizedDescription ?? "相机运行异常，请重试或改用「粘贴链接」。"
                    self?.onError(msg)
                }
            )
        }

        func start() {
            sessionQueue.async { [weak self] in
                guard let self else { return }
                if !self.isConfigured {
                    guard self.configureSession() else { return }
                    self.isConfigured = true
                }
                if !self.session.isRunning {
                    self.session.startRunning()
                }
            }
        }

        func stop() {
            sessionQueue.async { [weak self] in
                guard let self else { return }
                if self.session.isRunning {
                    self.session.stopRunning()
                }
            }
        }

        private func configureSession() -> Bool {
            session.beginConfiguration()
            defer { session.commitConfiguration() }

            if session.canSetSessionPreset(.high) {
                session.sessionPreset = .high
            }
            if session.isMultitaskingCameraAccessSupported {
                session.isMultitaskingCameraAccessEnabled = true
            }

            let device = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)
                ?? AVCaptureDevice.default(for: .video)
            guard let device else {
                reportError("当前设备无可用相机，请关闭后点击「粘贴链接」完成同步。")
                return false
            }
            captureDevice = device

            if device.isFocusModeSupported(.continuousAutoFocus) {
                do {
                    try device.lockForConfiguration()
                    device.focusMode = .continuousAutoFocus
                    device.unlockForConfiguration()
                } catch {
                    // Continue with default focus mode.
                }
            }

            let input: AVCaptureDeviceInput
            do {
                input = try AVCaptureDeviceInput(device: device)
            } catch {
                reportError("无法打开相机输入：\(error.localizedDescription)")
                return false
            }

            guard session.canAddInput(input) else {
                reportError("无法添加相机输入，请关闭后点击「粘贴链接」完成同步。")
                return false
            }
            session.addInput(input)

            let metadataOutput = AVCaptureMetadataOutput()
            guard session.canAddOutput(metadataOutput) else {
                reportError("无法初始化二维码扫描输出，请改用「粘贴链接」。")
                return false
            }
            session.addOutput(metadataOutput)
            metadataOutput.setMetadataObjectsDelegate(self, queue: DispatchQueue.main)
            if metadataOutput.availableMetadataObjectTypes.contains(.qr) {
                metadataOutput.metadataObjectTypes = [.qr]
            } else {
                reportError("当前相机不支持二维码识别，请改用「粘贴链接」。")
                return false
            }

            return true
        }

        private func reportError(_ message: String) {
            DispatchQueue.main.async { [onError] in
                onError(message)
            }
        }

        func metadataOutput(
            _ output: AVCaptureMetadataOutput,
            didOutput metadataObjects: [AVMetadataObject],
            from connection: AVCaptureConnection
        ) {
            guard !didDetect,
                  let readable = metadataObjects.first as? AVMetadataMachineReadableCodeObject,
                  readable.type == .qr,
                  let value = readable.stringValue?.trimmingCharacters(in: .whitespacesAndNewlines),
                  !value.isEmpty else {
                return
            }
            didDetect = true
            stop()
            onCodeDetected(value)
        }
    }
}
