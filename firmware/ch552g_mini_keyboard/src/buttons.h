#pragma once

#include <stdint.h>

// Button setup: pins come from board.h
void buttons_setup(void);

// Button update task
void buttons_update(void);
