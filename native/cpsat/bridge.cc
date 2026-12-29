// Offline feasibility and bounded integer optimization. The input is the same row-major 0/1 model
// Negative seed requests optimization of the shared integer quality model.
#include <chrono>
#include <cmath>
#include <algorithm>
#include "ortools/sat/cp_model_solver.h"
#include "ortools/sat/sat_parameters.pb.h"
#include "ortools/util/time_limit.h"
#include <atomic>
#include <cstdint>
#include <memory>
using namespace operations_research;
using namespace operations_research::sat;
struct Matrix {
  int columns, rows, nonzeros, warm_count;
  const int *start, *index;
  const double *value, *cost, *lower, *upper, *row_lower, *row_upper;
  const int *warm_index;
  double *solution;
};
#define API extern "C" __attribute__((visibility("default")))
API void* jadwali_cp_new() {
  return new(std::nothrow) std::atomic<bool>(false);
}
API void jadwali_cp_cancel(void* token) {
  static_cast<std::atomic<bool>*>(token)->store(true);
}
API void jadwali_cp_free(void* token) {
  delete static_cast<std::atomic<bool>*>(token);
}
API int jadwali_cp_solve(const Matrix* m, void* token, int ms, int seed) {
  if (!m || !token || ms < 1 || m->columns <= 0 || m->columns > 30000 ||
      m->rows <= 0 || m->rows > 30000 || m->nonzeros > 350000) return -1;
  auto* stop = static_cast<std::atomic<bool>*>(token);
  if (stop->load()) return 0;
  try {
    const auto started = std::chrono::steady_clock::now();
    CpModelProto cp;
    const bool optimize = seed < 0;
    bool boolean = true;
    auto bound=[](double x)->int64_t{return std::llround(std::clamp(x,-1.e12,1.e12));};
    for (int i=0; i<m->columns; ++i) {
      auto* var = cp.add_variables();
      var->add_domain(bound(m->lower[i]));
      var->add_domain(bound(m->upper[i]));
      boolean &= m->upper[i] == 1;
      if (optimize && m->cost[i] != 0) {
        auto* objective = cp.mutable_objective();
        objective->add_vars(i);
        objective->add_coeffs(std::llround(m->cost[i]*10.0));
      }
    }
    for (int i=0; i<m->rows; ++i) {
      auto* ct = cp.add_constraints();
      int64_t lo=bound(m->row_lower[i]), hi=bound(m->row_upper[i]);
      if (lo > hi) return 3;
      if (!optimize && boolean && hi==1 && (lo==0 || lo==1)) {
        auto* literals = lo ? ct->mutable_exactly_one() : ct->mutable_at_most_one();
        for(int k=m->start[i]; k<m->start[i+1]; ++k)
          literals->add_literals(m->index[k]);
      } else {
        auto* l = ct->mutable_linear();
        l->add_domain(lo);
        l->add_domain(hi);
        for(int k=m->start[i]; k<m->start[i+1]; ++k) {
          l->add_vars(m->index[k]);
          l->add_coeffs(bound(m->value[k]));
        }
      }
    }
    if ((optimize || seed % 2 == 0) && m->warm_count > 0) {
      auto* hint = cp.mutable_solution_hint();
      for(int i=0; i<m->warm_count; ++i) {
        hint->add_vars(m->warm_index[i]);
        hint->add_values(1);
      }
    }
    if (stop->load()) return 0;
    SatParameters p;
    p.set_num_workers(1);
    p.set_max_time_in_seconds(ms / 1000.0);
    p.set_linearization_level(optimize ? 1 : seed % 2);
    p.set_random_seed(optimize ? 42 : seed);
    p.set_stop_after_first_solution(!optimize);
    // A light presolve can quickly find a witness on large shared-staff
    // boards. Reserve part of the same wall-clock budget for a fresh solve
    // with full probing and symmetry handling when that attempt stalls.
    const auto solve = [&](const SatParameters& settings) {
      Model model;
      model.Add(NewSatParameters(settings));
      model.GetOrCreate<TimeLimit>()->RegisterExternalBooleanAsLimit(stop);
      return SolveCpModel(cp,&model);
    };
    const auto remaining = [&]() {
      return ms / 1000.0 - std::chrono::duration<double>(
          std::chrono::steady_clock::now() - started).count();
    };
    const bool fast = !optimize && seed == 0 && m->columns >= 1000 &&
                      m->warm_count == 0;
    CpSolverResponse answer;
    if (fast) {
      auto light = p;
      light.set_cp_model_probing_level(0);
      light.set_symmetry_level(0);
      light.set_max_presolve_iterations(1);
      const auto left = remaining();
      if (left <= 0) return 0;
      light.set_max_time_in_seconds(ms >= 2500 ? std::min(2.05, left * 0.55) : left);
      answer = solve(light);
    }
    if (!fast || (answer.status()==CpSolverStatus::UNKNOWN && ms >= 2500)) {
      if (stop->load()) return 0;
      if (fast) {
        const auto left = remaining();
        if (left <= 0) return 0;
        p.set_max_time_in_seconds(left);
      }
      answer = solve(p);
    }
    if (answer.status()==CpSolverStatus::INFEASIBLE) return 3;
    if (answer.status()==CpSolverStatus::UNKNOWN) return 0;
    if ((answer.status()!=CpSolverStatus::FEASIBLE &&
         answer.status()!=CpSolverStatus::OPTIMAL) ||
        answer.solution_size()!=m->columns) return -1;
    for (int i=0; i<m->columns; ++i) m->solution[i]=answer.solution(i);
    return 1;
  } catch (...) { return -1; }
}
