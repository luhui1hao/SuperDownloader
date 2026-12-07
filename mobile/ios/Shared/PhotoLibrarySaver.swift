import Foundation
import Photos
import UIKit

/// Saves downloaded images, videos, and iOS Live Photos directly to the Photos library.
enum PhotoLibrarySaver {
    enum SaveError: LocalizedError {
        case permissionDenied
        case unsupportedFile

        var errorDescription: String? {
            switch self {
            case .permissionDenied:
                return "Photos library permission is required to save media."
            case .unsupportedFile:
                return "Unsupported media file format."
            }
        }
    }

    static func ensureAddOnlyPermission() async throws {
        let status = await PHPhotoLibrary.requestAuthorization(for: .addOnly)
        guard status == .authorized || status == .limited else {
            throw SaveError.permissionDenied
        }
    }

    static func saveImage(at fileUrl: URL) async throws {
        try await ensureAddOnlyPermission()
        do {
            try await PHPhotoLibrary.shared().performChanges {
                PHAssetCreationRequest.forAsset().addResource(with: .photo, fileURL: fileUrl, options: nil)
            }
        } catch {
            // Fallback for WebP/AVIF or mismatched extensions that PHAssetCreationRequest rejects directly.
            let rawData = try Data(contentsOf: fileUrl)
            guard let image = UIImage(data: rawData),
                  let jpegData = image.jpegData(compressionQuality: 0.96) else {
                throw error
            }
            try await PHPhotoLibrary.shared().performChanges {
                PHAssetCreationRequest.forAsset().addResource(with: .photo, data: jpegData, options: nil)
            }
        }
    }

    static func saveVideo(at fileUrl: URL) async throws {
        try await ensureAddOnlyPermission()
        try await PHPhotoLibrary.shared().performChanges {
            PHAssetCreationRequest.forAsset().addResource(with: .video, fileURL: fileUrl, options: nil)
        }
    }

    /// Pairs a still image and a companion motion video into a native iOS Live Photo asset.
    static func saveLivePhoto(imageUrl: URL, videoUrl: URL) async throws {
        try await ensureAddOnlyPermission()
        try await PHPhotoLibrary.shared().performChanges {
            let request = PHAssetCreationRequest.forAsset()
            request.addResource(with: .photo, fileURL: imageUrl, options: nil)
            request.addResource(with: .pairedVideo, fileURL: videoUrl, options: nil)
        }
    }
}
