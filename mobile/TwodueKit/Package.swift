// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "TwodueKit",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [.library(name: "TwodueKit", targets: ["TwodueKit"])],
    targets: [.target(name: "TwodueKit")]
)
