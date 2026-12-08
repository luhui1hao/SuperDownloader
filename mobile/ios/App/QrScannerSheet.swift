import AVFoundation
import SwiftUI
import UIKit

/// Native AVFoundation QR scanner sheet for scanning desktop Cookie sync QR codes.
struct QrScannerSheet: View {
    @Environment(\.dismiss) private var dismiss
    let onScanned: (String) -> Void

    @State private var cameraPermission: AVAuthorizationStatus = AVCaptureDevice.authorizationStatus(for: .video)
    @State private var scannerError: String?

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()

            if cameraPermission == .authorized {
                QrCameraPreview(
                    onCodeDetected: { code in
                        SdHaptics.light()
                        dismiss()
                        onScanned(code)
                    },
                    onError: { message in
                        scannerError = message
                    }
                )
                .ignoresSafeArea()

                scannerOverlay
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
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 18)
                            .padding(.vertical, 10)
                            .background(SdColors.primary, in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
            }

            if let scannerError {
                VStack(spacing: 10) {
                    Text(scannerError)
                        .font(.subheadline)
                        .foregroundStyle(.white)
                        .multilineTextAlignment(.center)
                        .padding(.horizontal, 24)
                }
                .padding(20)
                .background(.black.opacity(0.78), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                .padding(.horizontal, 24)
            }

            VStack {
                HStack {
                    Spacer()
                    Button {
                        dismiss()
                    } label: {
                        Text("关闭")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 14)
                            .padding(.vertical, 7)
                            .background(.black.opacity(0.55), in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
                .padding(.horizontal, 18)
                .padding(.top, 18)

                Spacer()

                if cameraPermission == .authorized && scannerError == nil {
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
        .task {
            if cameraPermission == .notDetermined {
                let granted = await AVCaptureDevice.requestAccess(for: .video)
                cameraPermission = granted ? .authorized : .denied
            }
        }
    }

    private var scannerOverlay: some View {
        RoundedRectangle(cornerRadius: 22, style: .continuous)
            .strokeBorder(SdColors.primary, lineWidth: 2.5)
            .frame(width: 240, height: 240)
            .shadow(color: .black.opacity(0.4), radius: 8)
    }
}

private struct QrCameraPreview: UIViewControllerRepresentable {
    let onCodeDetected: (String) -> Void
    let onError: (String) -> Void

    func makeUIViewController(context: Context) -> QrCameraViewController {
        QrCameraViewController(onCodeDetected: onCodeDetected, onError: onError)
    }

    func updateUIViewController(_ uiViewController: QrCameraViewController, context: Context) {}
}

private final class QrCameraViewController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
    private let onCodeDetected: (String) -> Void
    private let onError: (String) -> Void
    private let session = AVCaptureSession()
    private var previewLayer: AVCaptureVideoPreviewLayer?
    private var didDetect = false

    init(onCodeDetected: @escaping (String) -> Void, onError: @escaping (String) -> Void) {
        self.onCodeDetected = onCodeDetected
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

        guard let device = AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: device),
              session.canAddInput(input) else {
            onError("当前设备无可用相机，请关闭后点击「粘贴链接」完成同步。")
            return
        }
        session.addInput(input)

        let metadataOutput = AVCaptureMetadataOutput()
        guard session.canAddOutput(metadataOutput) else {
            onError("无法初始化二维码扫描输出，请改用「粘贴链接」。")
            return
        }
        session.addOutput(metadataOutput)
        metadataOutput.setMetadataObjectsDelegate(self, queue: DispatchQueue.main)
        metadataOutput.metadataObjectTypes = [.qr]

        let preview = AVCaptureVideoPreviewLayer(session: session)
        preview.videoGravity = .resizeAspectFill
        preview.frame = view.bounds
        view.layer.addSublayer(preview)
        self.previewLayer = preview

        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            self?.session.startRunning()
        }
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        previewLayer?.frame = view.bounds
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        stopSession()
    }

    private func stopSession() {
        if session.isRunning {
            DispatchQueue.global(qos: .userInitiated).async { [weak self] in
                self?.session.stopRunning()
            }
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
        stopSession()
        onCodeDetected(value)
    }
}
