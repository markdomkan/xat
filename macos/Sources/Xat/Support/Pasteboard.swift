import AppKit

extension NSPasteboard {
    /// Leave only this text in it.
    func copy(_ text: String) {
        clearContents()
        setString(text, forType: .string)
    }
}
