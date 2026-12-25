import SwiftUI

/// The picture of a chat or a person, or their initials.
struct Avatar: View {
    @Environment(AppModel.self) private var model
    /// Whose picture to ask for if it is not here. `nil` if there is nobody to ask for.
    let id: String?
    let name: String
    let path: String?
    let size: CGFloat
    var isGroup = false

    var body: some View {
        Group {
            if let path, let image = ImageCache.shared.image(path) {
                Image(nsImage: image).resizable().scaledToFill()
            } else {
                monogram
            }
        }
        .frame(width: size, height: size)
        .clipShape(.circle)
        .onAppear { if let id, path == nil { model.requestAvatar(of: id) } }
    }

    /// Messages-style monogram: gray gradient with white initials or a person glyph.
    private var monogram: some View {
        ZStack {
            Circle().fill(
                LinearGradient(colors: [Color(white: 0.66), Color(white: 0.52)], startPoint: .top, endPoint: .bottom))
            Group {
                if initials.isEmpty {
                    Image(systemName: isGroup ? "person.2.fill" : "person.fill").font(.system(size: size * 0.45))
                } else {
                    Text(initials).font(.system(size: size * 0.4, weight: .medium, design: .rounded))
                }
            }
            .foregroundStyle(.white)
        }
    }

    private var initials: String {
        let words = name.split(separator: " ")
        guard words.first?.first?.isLetter == true else { return "" }
        return String(words.prefix(2).compactMap(\.first)).uppercased()
    }
}
