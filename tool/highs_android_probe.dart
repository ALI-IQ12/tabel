// Flutter entry point for release-mode Android benchmarks. Production builds
// use lib/main.dart and do not include the test fixture or this entry point.
import 'dart:convert';
import 'dart:isolate';

import 'package:flutter/material.dart';
import 'package:iraqi_school_timetable/services/schedule_improvement_service.dart';
import 'package:iraqi_school_timetable/services/schedule_search_controller.dart';

import 'highs_benchmark.dart';

Future<void> main() async {
  final binding = WidgetsFlutterBinding.ensureInitialized();
  final parts = binding.platformDispatcher.defaultRouteName
      .split('/')
      .where((part) => part.isNotEmpty)
      .toList();
  runApp(const SizedBox.shrink());
  final fixtureJson = utf8.decode(
    base64Decode(const String.fromEnvironment('JADWALI_TEST_FIXTURE')),
  );
  final fixture = (jsonDecode(fixtureJson) as Map).cast<String, Object?>();
  final engine = parts.first;
  if (engine == 'matrix') {
    final trials = int.parse(parts[1]);
    for (final scenario in benchmarkScenarios) {
      for (var trial = 1; trial <= trials; trial++) {
        final engines = trial.isOdd ? ['dart', 'highs'] : ['highs', 'dart'];
        for (final solver in engines) {
          final record = await _measure(fixture, scenario, solver, trial);
          debugPrint('JADWALI_BENCHMARK ${jsonEncode(record)}');
        }
      }
    }
    return;
  }
  final scenario = parts[1];
  if (engine == 'controller') {
    final controller = ScheduleSearchController();
    var nativeAccepted = false;
    final events = controller.events.listen((event) {
      if (event['engine'] == 'highs') nativeAccepted = true;
    });
    try {
      final input = benchmarkInput(fixture, scenario);
      if (scenario == 'partial') {
        // Exercise the native attempt for a substantial but incomplete draft.
        input['initialPlacements'] = rows(input['initialPlacements'])
            .take(135)
            .toList();
      }
      final solutions = await controller.start({
        ...input,
        'timeLimitMs': 60000,
        'improvementTimeMs': 500,
      });
      final best = solutions.firstOrNull;
      final placements = rows(best?['placements']);
      debugPrint(
        'JADWALI_BENCHMARK ${jsonEncode({'engine': engine, 'scenario': scenario, 'complete': best?['complete'] == true, 'nativeAccepted': nativeAccepted, 'placed': placements.length, 'auditedComplete': ScheduleImprovementService.valid(input, placements), 'requested': best?['requestedCount']})}',
      );
    } finally {
      await events.cancel();
      await controller.dispose();
    }
    return;
  }
  final trial = int.parse(parts[2]);
  final record = await _measure(fixture, scenario, engine, trial);
  debugPrint('JADWALI_BENCHMARK ${jsonEncode(record)}');
}

Future<Fixture> _measure(
  Fixture fixture,
  String scenario,
  String engine,
  int trial,
) => Isolate.run(
  () => measure(fixture, scenario, engine, const Duration(seconds: 8), trial),
);
