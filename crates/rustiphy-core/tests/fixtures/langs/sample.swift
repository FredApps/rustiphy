import Foundation

let maxItems = 3

/// Doc.
/// More.
class Service: Base, Runner {
    let repo: Repo
    init(repo: Repo) { self.repo = repo }

    func run(_ x: Int) -> Int {
        helper(x)
        self.helper(x)
        repo.save(x)
        Registry.add(x)
        return x
    }

    private func helper(_ x: Int) {}
}

protocol Runner {
    func run(_ x: Int) -> Int
}

struct Registry {
    static func add(_ x: Int) {}
}

enum Mode { case a, b }

extension Service {
    func extra() { helper(1) }
}

typealias Name = String

func topLevel(_ x: Int) { Registry.add(x) }
