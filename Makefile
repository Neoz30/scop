NAME = scop

FLAGS = -Wall -Wextra -Werror -I include -g
LIBS = -lSDL2 -lGL

BLDIR = build
SRDIR = src
SRCS = main.cpp loaderOBJ.cpp glad.cpp
OBJS = $(SRCS:%.cpp=$(BLDIR)/%.o)

all: $(NAME)

$(NAME): $(OBJS)
	c++ $^ -o $@ $(FLAGS) $(LIBS)
$(BLDIR)/%.o: $(SRDIR)/%.cpp | $(BLDIR)
	@mkdir -p $(@D)
	c++ $< -c -o $@ $(FLAGS)
$(BLDIR):
	@mkdir -p $(BLDIR)/

clean:
	rm -rf $(BLDIR)
fclean: clean
	rm -f $(NAME)
re: fclean all

.PHONY: all clean fclean re
