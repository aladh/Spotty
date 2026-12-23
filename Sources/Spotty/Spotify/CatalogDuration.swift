import Foundation

func roundedCatalogDurationSeconds(_ interval: TimeInterval) -> Int {
    boundedDurationSeconds(interval, rounding: .toNearestOrAwayFromZero)
}

func boundedDurationSeconds(
    _ interval: TimeInterval,
    rounding rule: FloatingPointRoundingRule
) -> Int {
    guard interval.isFinite, interval > 0 else { return 0 }
    let rounded = interval.rounded(rule)
    // `Double(Int.max)` rounds to the first unrepresentable positive Int value.
    guard rounded < TimeInterval(Int.max) else { return 0 }
    return Int(rounded)
}
