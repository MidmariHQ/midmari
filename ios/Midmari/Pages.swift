import PhotosUI
import SafariServices
import UIKit
import UniformTypeIdentifiers

/// The pages of iOS that open over the app for Rust: the photos, the files, and a page of the web.
@MainActor final class Pages: NSObject, PHPickerViewControllerDelegate, UIDocumentPickerDelegate,
    UIAdaptivePresentationControllerDelegate
{
    static let it = Pages()

    /// The page on top, so a new one can open over it.
    private var top: UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        var page = scenes.flatMap(\.windows).first { $0.isKeyWindow }?.rootViewController
        while let next = page?.presentedViewController { page = next }
        return page
    }

    func pick(pictures: Bool, endings: [String]) {
        guard let top else { return tell(nil) }
        let page: UIViewController
        if pictures {
            var wish = PHPickerConfiguration()
            wish.filter = .images
            let photos = PHPickerViewController(configuration: wish)
            photos.delegate = self
            page = photos
        } else {
            let types = endings.compactMap { UTType(filenameExtension: $0) }
            let files = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: true)
            files.delegate = self
            page = files
        }
        page.presentationController?.delegate = self
        top.present(page, animated: true)
    }

    func open(_ url: URL) {
        top?.present(SFSafariViewController(url: url), animated: true)
    }

    private func tell(_ file: URL?) {
        guard let file else { return midmari_picked(nil) }
        file.path.withCString { midmari_picked($0) }
    }

    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: true)
        guard let photo = results.first?.itemProvider else { return tell(nil) }
        // The app shows this name in its language, as for a new scene.
        let name = photo.suggestedName ?? "My scene"
        photo.loadFileRepresentation(forTypeIdentifier: UTType.image.identifier) { file, _ in
            // iOS deletes its file when this comes back.
            let picture = file.flatMap { Self.upright($0, name: name) }
            Task { @MainActor in Self.it.tell(picture) }
        }
    }

    /// A photo is often in a format or on a side that the app does not read, so it gets an upright JPG that fits any phone.
    private nonisolated static func upright(_ file: URL, name: String) -> URL? {
        let wish: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: 3000,
        ]
        guard let source = CGImageSourceCreateWithURL(file as CFURL, nil),
            let small = CGImageSourceCreateThumbnailAtIndex(source, 0, wish as CFDictionary),
            let data = UIImage(cgImage: small).jpegData(compressionQuality: 0.9)
        else { return nil }
        let name = name.replacingOccurrences(of: "/", with: " ")
        let copy = FileManager.default.temporaryDirectory.appendingPathComponent("\(name).jpg")
        do { try data.write(to: copy) } catch { return nil }
        return copy
    }

    func documentPicker(_ page: UIDocumentPickerViewController, didPickDocumentsAt files: [URL]) {
        tell(files.first)
    }

    func documentPickerWasCancelled(_ page: UIDocumentPickerViewController) {
        tell(nil)
    }

    /// A person swiped the page away.
    func presentationControllerDidDismiss(_ page: UIPresentationController) {
        tell(nil)
    }
}

/// Rust calls this on the main thread.
@c(midmari_pick) public func pick(_ pictures: Bool, _ endings: UnsafePointer<CChar>) {
    let endings = String(cString: endings).split(separator: ",").map(String.init)
    MainActor.assumeIsolated { Pages.it.pick(pictures: pictures, endings: endings) }
}

/// Rust calls this on any thread.
@c(midmari_open_page) public func openPage(_ url: UnsafePointer<CChar>) {
    guard let url = URL(string: String(cString: url)) else { return }
    Task { @MainActor in Pages.it.open(url) }
}
