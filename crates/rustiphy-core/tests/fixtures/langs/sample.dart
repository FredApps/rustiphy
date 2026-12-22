import 'dart:io';
import 'package:acme/src/repo.dart';
import 'util.dart' as util;

const limit = 3;

/// Doc.
/// More.
class Service extends Base with Mixin implements Runner {
  final Repo repo;
  Service(this.repo);
  Service.named(this.repo);

  int run(int x) {
    helper(x);
    this.helper(x);
    repo.save(x);
    Registry.add(x);
    util.format(x);
    return x;
  }

  void helper(int x) {}
  int get size => 3;
}

abstract class Runner { int run(int x); }
class Registry { static void add(int x) {} }
mixin Mixin {}
enum Mode { a, b }
extension Shout on String { String shout() => this; }
typedef Callback = void Function(int);

void topLevel(int x) => Registry.add(x);
