import SwiftUI

struct Avatar: View {
    @Environment(AppModel.self) private var model
    let jid: String
    let name: String
    let path: String?
    let size: CGFloat
    var group = false
    var fetch = true

    var body: some View {
        Group {
            if let path, let image = ImageCache.shared.image(path) {
                Image(nsImage: image).resizable().scaledToFill()
            } else {
                // Messages-style monogram: gray gradient with white initials or a person glyph.
                ZStack {
                    Circle().fill(
                        LinearGradient(
                            colors: [Color(white: 0.66), Color(white: 0.52)], startPoint: .top, endPoint: .bottom))
                    if initials.isEmpty {
                        Image(systemName: group ? "person.2.fill" : "person.fill")
                            .font(.system(size: size * 0.45)).foregroundStyle(.white)
                    } else {
                        Text(initials).font(.system(size: size * 0.4, weight: .medium, design: .rounded))
                            .foregroundStyle(.white)
                    }
                }
            }
        }
        .frame(width: size, height: size)
        .clipShape(.circle)
        .onAppear { if fetch && path == nil { model.requestAvatar(jid) } }
    }

    private var initials: String {
        let words = name.split(separator: " ")
        guard words.first?.first?.isLetter == true else { return "" }
        return String(words.prefix(2).compactMap(\.first)).uppercased()
    }
}
