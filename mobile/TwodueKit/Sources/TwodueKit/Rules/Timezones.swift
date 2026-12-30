import Foundation

public let popularTimezones = [
    "America/New_York", "America/Chicago", "America/Denver", "America/Los_Angeles",
    "America/Anchorage", "Pacific/Honolulu", "Europe/London", "Europe/Paris", "Europe/Berlin",
    "Asia/Tokyo", "Asia/Shanghai", "Asia/Kolkata", "Australia/Sydney", "Pacific/Auckland", "UTC",
]

public let allTimezones = TimeZone.knownTimeZoneIdentifiers.filter { $0.contains("/") }.sorted()

public func timezoneLabelPure(_ timezone: String) -> String {
    timezone.replacingOccurrences(of: "_", with: " ")
}

public func timezonesMatchingPure(_ search: String) -> [String] {
    let wanted = trimmedPure(search).lowercased()
    return (["UTC"] + allTimezones).filter {
        timezoneLabelPure($0).lowercased().contains(wanted)
    }
}
