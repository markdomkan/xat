import Foundation
import Sparkle

/// Sparkle checks GitHub Releases, downloads new versions and installs them.
enum Updates {
    /// nil when the app has no update key, as in `swift run`: Sparkle cannot check signatures there.
    @MainActor static let controller: SPUStandardUpdaterController? =
        (Bundle.main.object(forInfoDictionaryKey: "SUPublicEDKey") as? String).map { _ in
            SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: nil, userDriverDelegate: nil)
        }
}
