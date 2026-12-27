// Independent evaluator using the unmodified original project.
import 'dart:convert';
import 'dart:io';

import 'package:iraqi_school_timetable/services/schedule_comparison_service.dart';
import 'package:iraqi_school_timetable/services/schedule_improvement_service.dart';
import 'package:iraqi_school_timetable/services/unified_schedule_service.dart';

void main(List<String> argv) {
  final data = jsonDecode(File(argv.first).readAsStringSync()) as List;
  for (final run in data) {
    final input = Map<String, Object?>.from(run['input']);
    final sample = (run['rust'] as List)
        .map((x) => Map<String, Object?>.from(x))
        .toList();
    final compact = (run['compact'] as List)
        .map((x) => Map<String, Object?>.from(x))
        .toList();
    final good = ScheduleImprovementService.valid(input, sample);
    final partial = ScheduleImprovementService.validPartial(input, sample);
    final sw = Stopwatch()..start();
    final out = const UnifiedScheduleService().generate(
      input: input,
      timeLimit: const Duration(seconds: 3),
    );
    sw.stop();
    final arr = out.placements;
    final valid = ScheduleImprovementService.valid(input, arr);
    final timer = Stopwatch()..start();
    final optimized = valid
        ? const ScheduleImprovementService().improve(
            input: input,
            seed: arr,
            profile: 'teacher_gaps',
            maxCandidates: 3000,
            timeLimit: const Duration(seconds: 15),
          )
        : arr;
    timer.stop();
    List<int> evaluate(List<Map<String, Object?>> board) {
      final q = ScheduleComparisonService.evaluate(
        entries: board,
        before: rows(input['initialPlacements']),
        slots: rows(input['slots']),
        days: rows(input['days']),
        requirements: rows(input['requirements']),
      );
      return [
        for (final p in [
          'minimal_changes',
          'balanced_subjects',
          'teacher_gaps',
        ])
          ScheduleImprovementService.score(q, p, {}),
      ];
    }

    if (jsonEncode(evaluate(compact)) != jsonEncode(run['scores']))
      throw StateError(
        'Quality mismatch: ${run["name"]} ${evaluate(compact)} ${run["scores"]}',
      );
    int gaps(List<Map<String, Object?>> rows) {
      final by = <String, List<int>>{};
      for (final r in rows) {
        (by['${r['teacher_id']}:${r['day_id']}'] ??= []).add(
          r['slot_id'] as int,
        );
      }
      var n = 0;
      for (final v in by.values) {
        v.sort();
        n += v.last - v.first + 1 - v.length;
      }
      return n;
    }

    print(
      jsonEncode({
        'name': run['name'],
        'want': out.requestedCount,
        'dart': arr.length,
        'dart_valid': valid,
        'dart_gaps': gaps(arr),
        'dart_us': sw.elapsedMicroseconds,
        'dart_after': gaps(optimized),
        'dart_after_valid': ScheduleImprovementService.valid(input, optimized),
        'dart_improve_us': timer.elapsedMicroseconds,
        'scores_dart': evaluate(optimized),
        'scores_rust': evaluate(compact),
        'rust': sample.length,
        'rust_valid': good,
        'rust_partial': partial,
        'rust_gaps': gaps(sample),
        'rust_us': run['us'],
        'after': gaps(compact),
        'after_valid': ScheduleImprovementService.valid(input, compact),
        'after_us': run['compact_us'],
      }),
    );
  }
}
