import SwiftUI

/// A small square picture with round corners, from a file. Nothing if there is none.
struct Thumbnail: View {
    let path: String?
    let size: CGFloat

    var body: some View {
        if let path, let image = ImageCache.shared.image(path) {
            Image(nsImage: image).resizable().scaledToFill()
                .frame(width: size, height: size)
                .clipShape(.rect(cornerRadius: 6))
        }
    }
}
